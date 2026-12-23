use std::fmt;
use std::io::Cursor;
use std::sync::Arc;

use kira::sound::static_sound::{StaticSoundData, StaticSoundSettings};
#[cfg(not(target_arch = "wasm32"))]
use kira::sound::streaming::StreamingSoundData;
use kira::Frame;

/// Why a sound could not be loaded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundError(String);

impl fmt::Display for SoundError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "could not load sound: {}", self.0)
    }
}

impl std::error::Error for SoundError {}

/// Cheap to clone; copies share the samples.
///
/// A sound asset, stored in `Assets<Sound>`. Reads wav, ogg, mp3 and flac.
#[derive(Clone)]
pub struct Sound {
    /// How many one-shot copies may play at once. Starting another one stops
    /// the oldest. Does not limit audio sources or music.
    pub max_copies: usize,
    pub(crate) data: SoundData,
    seconds: f32,
}

impl fmt::Debug for Sound {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sound")
            .field("seconds", &self.seconds)
            .field("max_copies", &self.max_copies)
            .finish_non_exhaustive()
    }
}

// Games have few sounds, so their size here does not matter.
#[allow(clippy::large_enum_variant)]
#[derive(Clone)]
pub(crate) enum SoundData {
    Decoded(StaticSoundData),
    /// Compressed file contents, decoded while playing: on a thread, or in
    /// browsers a little at a time.
    Streamed(Arc<[u8]>),
}

impl Sound {
    /// Decodes the whole file now. Best for sound effects.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, SoundError> {
        let data = StaticSoundData::from_cursor(Cursor::new(bytes))
            .map_err(|error| SoundError(error.to_string()))?;
        if data.frames.is_empty() || data.sample_rate == 0 {
            return Err(SoundError("the file contains no audio".into()));
        }
        Ok(Self::decoded(data))
    }

    /// Keeps the file compressed and decodes it while playing. Best for music.
    pub fn streamed(bytes: impl Into<Arc<[u8]>>) -> Result<Self, SoundError> {
        let bytes = bytes.into();
        #[cfg(not(target_arch = "wasm32"))]
        if let Ok(stream) = StreamingSoundData::from_cursor(Cursor::new(bytes.clone())) {
            if stream.num_frames() > 0 {
                return Ok(Self {
                    max_copies: 1,
                    seconds: stream.duration().as_secs_f32(),
                    data: SoundData::Streamed(bytes),
                });
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Ok(seconds) = crate::stream::seconds(&bytes) {
            return Ok(Self {
                max_copies: 1,
                seconds,
                data: SoundData::Streamed(bytes),
            });
        }
        // Some files do not state their length, which streaming needs.
        Self::from_bytes(&bytes)
    }

    /// A sound from mono samples in -1..1.
    pub fn from_samples(sample_rate: u32, samples: &[f32]) -> Self {
        // An empty sound could never finish or loop.
        let samples = if samples.is_empty() { &[0.0] } else { samples };
        Self::decoded(StaticSoundData {
            sample_rate: sample_rate.max(1),
            frames: samples.iter().map(|&s| Frame::from_mono(s)).collect(),
            settings: StaticSoundSettings::default(),
            slice: None,
        })
    }

    pub fn with_max_copies(mut self, max_copies: usize) -> Self {
        self.max_copies = max_copies;
        self
    }

    /// Length in seconds at normal pitch.
    pub fn seconds(&self) -> f32 {
        self.seconds
    }

    fn decoded(data: StaticSoundData) -> Self {
        Self {
            max_copies: 8,
            seconds: data.duration().as_secs_f32(),
            data: SoundData::Decoded(data),
        }
    }
}
