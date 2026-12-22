use std::f32::consts::TAU;

use crate::Sound;

const SAMPLE_RATE: u32 = 44_100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Square,
    Triangle,
    /// Random values; the frequency controls how rough it sounds.
    Noise,
}

/// Generates simple effects, so a game has sound before it has sound files.
/// Start from a preset and change what you like, then `sounds.add(synth.into())`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Synth {
    pub wave: Wave,
    pub seconds: f32,
    /// Frequency in Hz at the start and the end.
    pub frequency: (f32, f32),
    /// Multiplies the frequency from this time on, in seconds.
    pub step: Option<(f32, f32)>,
    /// Seconds until full volume.
    pub attack: f32,
    /// How fast it fades: 1 is steady, higher values are punchier.
    pub decay: f32,
    pub volume: f32,
}

impl Synth {
    pub fn jump() -> Self {
        Self {
            wave: Wave::Square,
            seconds: 0.22,
            frequency: (220.0, 660.0),
            step: None,
            attack: 0.005,
            decay: 1.5,
            volume: 0.2,
        }
    }

    pub fn coin() -> Self {
        Self {
            wave: Wave::Triangle,
            seconds: 0.35,
            frequency: (988.0, 988.0),
            step: Some((0.07, 4.0 / 3.0)),
            attack: 0.002,
            decay: 1.5,
            volume: 0.35,
        }
    }

    pub fn hit() -> Self {
        Self {
            wave: Wave::Noise,
            seconds: 0.16,
            frequency: (9000.0, 900.0),
            step: None,
            attack: 0.001,
            decay: 2.5,
            volume: 0.4,
        }
    }

    pub fn explosion() -> Self {
        Self {
            wave: Wave::Noise,
            seconds: 0.9,
            frequency: (5000.0, 150.0),
            step: None,
            attack: 0.004,
            decay: 2.0,
            volume: 0.5,
        }
    }

    pub fn click() -> Self {
        Self {
            wave: Wave::Sine,
            seconds: 0.03,
            frequency: (1400.0, 900.0),
            step: None,
            attack: 0.001,
            decay: 2.0,
            volume: 0.3,
        }
    }

    pub fn samples(&self) -> Vec<f32> {
        // Capped so a typo cannot use up all memory.
        let count = (self.seconds.clamp(0.0, 30.0) * SAMPLE_RATE as f32) as usize;
        let (start, end) = (self.frequency.0.max(1.0), self.frequency.1.max(1.0));
        let mut random = Random::default();
        let mut noise = random.signed();
        let mut phase = 0.0f32;
        (0..count)
            .map(|i| {
                let time = i as f32 / SAMPLE_RATE as f32;
                let progress = i as f32 / count as f32;
                let mut frequency = start * (end / start).powf(progress);
                if let Some((at, factor)) = self.step {
                    if time >= at {
                        frequency *= factor;
                    }
                }
                phase += frequency / SAMPLE_RATE as f32;
                if phase >= 1.0 {
                    phase = phase.fract();
                    noise = random.signed();
                }
                let value = match self.wave {
                    Wave::Sine => (phase * TAU).sin(),
                    Wave::Square => 1.0 - 2.0 * (phase >= 0.5) as i32 as f32,
                    Wave::Triangle => 1.0 - 4.0 * (phase - 0.5).abs(),
                    Wave::Noise => noise,
                };
                let attack = (time / self.attack.max(0.0001)).min(1.0);
                let fade = (1.0 - progress).powf(self.decay.max(0.0));
                (value * attack * fade * self.volume).clamp(-1.0, 1.0)
            })
            .collect()
    }
}

impl From<Synth> for Sound {
    fn from(synth: Synth) -> Self {
        Sound::from_samples(SAMPLE_RATE, &synth.samples())
    }
}

/// Small xorshift generator: good enough for noise and pitch variation.
pub(crate) struct Random(u32);

impl Default for Random {
    fn default() -> Self {
        Self(0x9E37_79B9)
    }
}

impl Random {
    /// In -1..1.
    pub fn signed(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}
