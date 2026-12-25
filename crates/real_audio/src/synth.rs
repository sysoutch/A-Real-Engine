use std::f32::consts::TAU;

use crate::Sound;

const SAMPLE_RATE: u32 = 44_100;

/// The low thump of a bang: where its pitch starts and ends in Hz, and how fast
/// it dies.
const THUMP: (f32, f32) = (90.0, 34.0);
const THUMP_FADE: f32 = 6.0;
/// How fast the loudness of a bang's rumble wavers, in Hz, and how much.
const ROLL_SPEED: f32 = 18.0;
const ROLL_DEPTH: f32 = 0.45;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wave {
    Sine,
    Square,
    Triangle,
    /// Random values; the frequency controls how rough it sounds.
    Noise,
    /// A bang: a low thump under rolling noise. The frequency is how bright it
    /// is, and the volume is its loudest point.
    Boom,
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
            wave: Wave::Boom,
            seconds: 1.4,
            frequency: (2400.0, 110.0),
            step: None,
            attack: 0.006,
            decay: 2.4,
            volume: 0.28,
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
        if self.wave == Wave::Boom {
            return self.boom(count);
        }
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
                    // Made by `boom`.
                    Wave::Boom => 0.0,
                };
                let attack = (time / self.attack.max(0.0001)).min(1.0);
                let fade = (1.0 - progress).powf(self.decay.max(0.0));
                (value * attack * fade * self.volume).clamp(-1.0, 1.0)
            })
            .collect()
    }

    fn boom(&self, count: usize) -> Vec<f32> {
        let (start, end) = (self.frequency.0.max(1.0), self.frequency.1.max(1.0));
        let rate = SAMPLE_RATE as f32;
        // How far a low-pass filter moves towards its input in one sample.
        let follow = |cutoff: f32| 1.0 - (-TAU * cutoff / rate).exp();
        let mut random = Random::default();
        // Twice filtered, so that nothing hisses.
        let (mut soft, mut softer) = (0.0f32, 0.0f32);
        let mut roll = 0.0f32;
        let mut phase = 0.0f32;
        let mut samples: Vec<f32> = (0..count)
            .map(|i| {
                let time = i as f32 / rate;
                let progress = i as f32 / count as f32;
                let cutoff = start * (end / start).powf(progress.sqrt());
                soft += (random.signed() - soft) * follow(cutoff);
                softer += (soft - softer) * follow(cutoff);
                roll += (random.signed() - roll) * follow(ROLL_SPEED);
                // The filtered noise is much weaker the duller it gets.
                let noise = softer * (rate / cutoff).sqrt() * 0.45;
                let waver = 1.0 + (roll * 12.0).clamp(-1.0, 1.0) * ROLL_DEPTH * progress;
                let pitch = THUMP.1 + (THUMP.0 - THUMP.1) * (-time * THUMP_FADE).exp();
                phase = (phase + pitch / rate).fract();
                let thump = (phase * TAU).sin() * (-time * THUMP_FADE).exp();
                let attack = (time / self.attack.max(0.0001)).min(1.0);
                let fade = (1.0 - progress).powf(self.decay.max(0.0));
                // Rounded off instead of cut off where it gets too strong.
                ((noise * waver + thump * 0.9) * attack * fade).tanh()
            })
            .collect();
        // The loudest point is the volume, whatever the settings.
        let loudest = samples.iter().fold(0.0f32, |most, v| most.max(v.abs()));
        let gain = self.volume.clamp(0.0, 1.0) / loudest.max(0.0001);
        samples.iter_mut().for_each(|value| *value *= gain);
        samples
    }
}

impl From<Synth> for Sound {
    fn from(synth: Synth) -> Self {
        Sound::from_samples(SAMPLE_RATE, &synth.samples())
    }
}

/// The loudest point of an engine. It plays all the time, so it is quiet.
const ENGINE_VOLUME: f32 = 0.35;
/// How often the engine of a propeller plane fires in a second, how loud each
/// multiple of that is, and how often a blade comes by.
const FIRES: f32 = 84.0;
const OVERTONES: [f32; 9] = [1.0, 0.62, 0.5, 0.3, 0.24, 0.14, 0.1, 0.06, 0.04];
const BLADES: f32 = 28.0;
/// The two whistles of a jet, in Hz.
const WHISTLES: [f32; 2] = [1244.0, 1873.0];

/// Noise without anything above `cutoff`, whose end goes over into its start.
fn endless_noise(count: usize, cutoff: f32) -> Vec<f32> {
    let part = 1.0 - (-TAU * cutoff / SAMPLE_RATE as f32).exp();
    let mut random = Random::default();
    let rough: Vec<f32> = (0..count).map(|_| random.signed()).collect();
    let (mut soft, mut softer) = (0.0f32, 0.0f32);
    let mut smooth = vec![0.0; count];
    // The second time around, the filter comes from the end of the sound.
    for _ in 0..2 {
        for (value, rough) in smooth.iter_mut().zip(&rough) {
            soft += (rough - soft) * part;
            softer += (soft - softer) * part;
            *value = softer;
        }
    }
    loudest(&mut smooth, 1.0);
    smooth
}

fn loudest(samples: &mut [f32], volume: f32) {
    let most = samples.iter().fold(0.0f32, |most, v| most.max(v.abs()));
    let gain = volume / most.max(0.0001);
    samples.iter_mut().for_each(|value| *value *= gain);
}

/// Two seconds, in which every whole frequency ends where it began.
fn endless(make: impl Fn(f32, usize) -> f32) -> Sound {
    let mut samples: Vec<f32> = (0..SAMPLE_RATE as usize * 2)
        .map(|index| make(index as f32 / SAMPLE_RATE as f32, index))
        .collect();
    loudest(&mut samples, ENGINE_VOLUME);
    Sound::from_samples(SAMPLE_RATE, &samples)
}

impl Sound {
    /// The hum of an engine with a propeller. Made to loop: change its pitch and
    /// volume with the throttle.
    pub fn propeller() -> Self {
        let air = endless_noise(SAMPLE_RATE as usize * 2, 700.0);
        endless(|time, index| {
            let hum: f32 = OVERTONES
                .iter()
                .enumerate()
                .map(|(over, loud)| {
                    // Each begins somewhere else, or all would peak at once.
                    let turn = time * FIRES * (over + 1) as f32 + (over * over) as f32 * 0.17;
                    (turn.fract() * TAU).sin() * loud
                })
                .sum();
            let beat = 1.0 + 0.22 * ((time * BLADES).fract() * TAU).sin();
            (hum + air[index] * 0.9) * beat
        })
    }

    /// The roar of a jet engine, made to loop like [`Sound::propeller`].
    pub fn jet_engine() -> Self {
        let roar = endless_noise(SAMPLE_RATE as usize * 2, 420.0);
        let hiss = endless_noise(SAMPLE_RATE as usize * 2, 2600.0);
        endless(|time, index| {
            let whistle: f32 = WHISTLES
                .iter()
                .map(|whistle| ((time * whistle).fract() * TAU).sin())
                .sum();
            roar[index] + hiss[index] * 0.35 + whistle * 0.035
        })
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
