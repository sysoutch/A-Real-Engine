use std::any::Any;
use std::time::Duration;

use kira::backend::Backend;
use kira::sound::static_sound::StaticSoundHandle;
#[cfg(not(target_arch = "wasm32"))]
use kira::sound::{
    streaming::{StreamingSoundData, StreamingSoundHandle},
    FromFileError,
};
use kira::sound::{PlaybackState, Region};
use kira::track::{TrackBuilder, TrackHandle};
use kira::{AudioManager, AudioManagerSettings, Decibels, Easing, Panning, PlaybackRate, Tween};

use crate::sound::SoundData;
use crate::{AudioSettings, Group, Sound};

/// Short enough to feel instant, long enough not to click.
pub(crate) const SMOOTH: f32 = 0.03;

/// How a sound is heard right now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Mix {
    pub volume: f32,
    pub pitch: f32,
    pub pan: f32,
}

impl Mix {
    /// Replaces values the mixer cannot handle, such as NaN.
    pub fn new(volume: f32, pitch: f32, pan: f32) -> Self {
        let finite = |value: f32, fallback| if value.is_finite() { value } else { fallback };
        Self {
            volume: finite(volume, 0.0).clamp(0.0, 4.0),
            pitch: finite(pitch, 1.0).clamp(0.05, 20.0),
            pan: finite(pan, 0.0).clamp(-1.0, 1.0),
        }
    }

    fn pan(&self) -> Panning {
        Panning(self.pan)
    }

    fn rate(&self) -> PlaybackRate {
        PlaybackRate(self.pitch as f64)
    }
}

fn decibels(volume: f32) -> Decibels {
    if volume > 0.001 {
        Decibels(20.0 * volume.min(4.0).log10())
    } else {
        Decibels::SILENCE
    }
}

fn tween(seconds: f32, easing: Easing) -> Tween {
    Tween {
        // The first `max` turns NaN into a number, which `clamp` needs.
        duration: Duration::from_secs_f32(seconds.max(0.0).clamp(0.001, 600.0)),
        easing,
        ..Tween::default()
    }
}

// Volume moves in decibels. These curves keep both sounds of a crossfade
// audible in the middle; straight lines would leave a gap.
fn fade_in(seconds: f32) -> Tween {
    tween(seconds, Easing::OutPowi(3))
}

fn fade_out(seconds: f32) -> Tween {
    tween(seconds, Easing::InPowi(3))
}

/// An open audio device with one mixer track per volume group.
pub(crate) struct Device {
    groups: [TrackHandle; Group::ALL.len()],
    master: TrackHandle,
    settings: AudioSettings,
    paused: [bool; Group::ALL.len()],
    all_paused: bool,
    /// The kira manager. Never read, but dropping it closes the device.
    #[cfg_attr(not(test), allow(dead_code))]
    pub manager: Box<dyn Any + Send + Sync>,
}

impl Device {
    pub fn open<B>(backend_settings: B::Settings, settings: &AudioSettings) -> Result<Self, String>
    where
        B: Backend + Send + Sync + 'static,
        B::Error: std::fmt::Debug,
    {
        let mut manager = AudioManager::<B>::new(AudioManagerSettings {
            capacities: Default::default(),
            main_track_builder: Default::default(),
            internal_buffer_size: 128,
            backend_settings,
        })
        .map_err(|error| format!("{error:?}"))?;
        let mut master = manager
            .add_sub_track(TrackBuilder::new().volume(decibels(settings.master_volume())))
            .map_err(|error| error.to_string())?;
        let mut group = |group| {
            master
                .add_sub_track(
                    TrackBuilder::new()
                        .volume(decibels(settings.volume(group)))
                        .sound_capacity(256),
                )
                .map_err(|error| error.to_string())
        };
        let [a, b, c, d] = Group::ALL;
        Ok(Self {
            groups: [group(a)?, group(b)?, group(c)?, group(d)?],
            master,
            settings: settings.clone(),
            paused: Default::default(),
            all_paused: false,
            manager: Box::new(manager),
        })
    }

    pub fn update(
        &mut self,
        settings: &AudioSettings,
        paused: [bool; Group::ALL.len()],
        all_paused: bool,
    ) {
        let smooth = tween(SMOOTH, Easing::Linear);
        if self.settings != *settings {
            self.settings = settings.clone();
            self.master
                .set_volume(decibels(settings.master_volume()), smooth);
            for (track, group) in self.groups.iter_mut().zip(Group::ALL) {
                track.set_volume(decibels(settings.volume(group)), smooth);
            }
        }
        let tracks = self.groups.iter_mut().zip(&mut self.paused).zip(paused);
        for ((track, current), wanted) in
            tracks.chain([((&mut self.master, &mut self.all_paused), all_paused)])
        {
            if *current != wanted {
                *current = wanted;
                if wanted {
                    track.pause(fade_out(SMOOTH));
                } else {
                    track.resume(fade_in(SMOOTH));
                }
            }
        }
    }

    #[cfg(test)]
    pub fn sounds_playing(&self) -> usize {
        self.groups.iter().map(|track| track.num_sounds()).sum()
    }

    pub fn play(
        &mut self,
        sound: &Sound,
        group: Group,
        mix: Mix,
        looping: bool,
        fade: f32,
    ) -> Result<Playing, String> {
        let track = &mut self.groups[group as usize];
        let fade = (fade > 0.0).then(|| fade_in(fade));
        let region = looping.then(|| Region::from(..));
        match &sound.data {
            SoundData::Decoded(data) => track
                .play(
                    data.volume(decibels(mix.volume))
                        .playback_rate(mix.rate())
                        .panning(mix.pan())
                        .fade_in_tween(fade)
                        .loop_region(region),
                )
                .map(Playing::Decoded)
                .map_err(|error| error.to_string()),
            #[cfg(target_arch = "wasm32")]
            SoundData::Streamed(bytes) => track
                .play(crate::stream::Stream {
                    bytes: bytes.clone(),
                    volume: decibels(mix.volume),
                    rate: mix.rate(),
                    pan: mix.pan(),
                    looping,
                    fade_in: fade,
                })
                .map(Playing::Streamed)
                .map_err(|error| error.to_string()),
            #[cfg(not(target_arch = "wasm32"))]
            SoundData::Streamed(bytes) => {
                let data = StreamingSoundData::from_cursor(std::io::Cursor::new(bytes.clone()))
                    .map_err(|error| error.to_string())?;
                track
                    .play(
                        data.volume(decibels(mix.volume))
                            .playback_rate(mix.rate())
                            .panning(mix.pan())
                            .fade_in_tween(fade)
                            .loop_region(region),
                    )
                    .map(Playing::Streamed)
                    .map_err(|error| error.to_string())
            }
        }
    }
}

/// A sound that has started.
pub(crate) enum Playing {
    Decoded(StaticSoundHandle),
    #[cfg(not(target_arch = "wasm32"))]
    Streamed(StreamingSoundHandle<FromFileError>),
    #[cfg(target_arch = "wasm32")]
    Streamed(crate::stream::StreamHandle),
    /// No device. Counts down, so that games waiting for a sound to end
    /// behave the same.
    Silent {
        seconds_left: f32,
    },
}

/// Runs the same code on both kinds of kira handle.
macro_rules! with_handle {
    ($playing:expr, $handle:ident => $body:expr) => {
        match $playing {
            Playing::Decoded($handle) => $body,
            Playing::Streamed($handle) => $body,
            Playing::Silent { .. } => {}
        }
    };
}

impl Playing {
    pub fn is_silent(&self) -> bool {
        matches!(self, Playing::Silent { .. })
    }

    pub fn set_mix(&mut self, mix: Mix, seconds: f32) {
        let tween = tween(seconds, Easing::Linear);
        with_handle!(self, handle => {
            handle.set_volume(decibels(mix.volume), tween);
            handle.set_playback_rate(mix.rate(), tween);
            handle.set_panning(mix.pan(), tween);
        })
    }

    pub fn set_looping(&mut self, looping: bool) {
        let region = looping.then(|| Region::from(..));
        with_handle!(self, handle => handle.set_loop_region(region))
    }

    pub fn set_paused(&mut self, paused: bool, fade: f32) {
        with_handle!(self, handle => if paused {
            handle.pause(fade_out(fade));
        } else {
            handle.resume(fade_in(fade));
        })
    }

    /// The sound ends on its own after this, even though the handle is gone.
    pub fn stop(mut self, fade: f32) {
        with_handle!(&mut self, handle => handle.stop(fade_out(fade.max(SMOOTH))))
    }

    /// `elapsed` is how much of the sound a silent one should skip.
    pub fn finished(&mut self, elapsed: f32) -> bool {
        match self {
            Playing::Decoded(handle) => handle.state() == PlaybackState::Stopped,
            Playing::Streamed(handle) => {
                if let Some(error) = handle.pop_error() {
                    log::error!("a streamed sound stopped early: {error}");
                }
                handle.state() == PlaybackState::Stopped
            }
            Playing::Silent { seconds_left } => {
                *seconds_left -= elapsed;
                *seconds_left <= 0.0
            }
        }
    }
}
