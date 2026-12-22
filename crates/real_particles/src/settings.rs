use std::ops::{Add, Mul};

use real_engine::glam::{Vec3, Vec4};
use serde::{Deserialize, Serialize};

use crate::pictures::Picture;

/// A random value between `min` and `max`, picked once per particle.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Span {
    pub min: f32,
    pub max: f32,
}

impl From<f32> for Span {
    fn from(value: f32) -> Self {
        Self {
            min: value,
            max: value,
        }
    }
}

impl From<(f32, f32)> for Span {
    fn from((min, max): (f32, f32)) -> Self {
        Self { min, max }
    }
}

/// Values at points in a particle's life, from 0 (birth) to 1 (death), in
/// ascending order. Blends linearly in between.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Curve<T>(pub Vec<(f32, T)>);

impl<T: Copy + Add<Output = T> + Mul<f32, Output = T>> Curve<T> {
    pub fn new(keys: impl Into<Vec<(f32, T)>>) -> Self {
        Self(keys.into())
    }

    pub fn constant(value: T) -> Self {
        Self(vec![(0.0, value)])
    }

    /// `None` if there are no keys.
    pub fn sample(&self, time: f32) -> Option<T> {
        let next = self.0.partition_point(|(key, _)| *key <= time);
        let Some(&(end, to)) = self.0.get(next) else {
            return self.0.last().map(|(_, value)| *value);
        };
        if next == 0 {
            return Some(to);
        }
        let (start, from) = self.0[next - 1];
        let blend = (time - start) / (end - start);
        Some(from * (1.0 - blend) + to * blend)
    }
}

/// Where particles appear and which way they fly. "Up" is the emitter's own Y
/// axis, so rotate the emitter to aim it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    /// Flies in all directions.
    Point,
    /// Flies outward. Lies on the ground in 3D and faces the camera in 2D.
    Circle { radius: f32 },
    /// Flies outward. The same as a circle in 2D.
    Sphere { radius: f32 },
    /// Flies up.
    Box { size: Vec3 },
    /// Flies up, at most `angle` radians to the side, from a disc with the
    /// given radius.
    Cone { angle: f32, radius: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Space {
    /// Particles stay behind when the emitter moves.
    World,
    /// Particles move and turn with the emitter.
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Blend {
    Alpha,
    /// Adds light, for fire and magic.
    Additive,
}

/// Many particles at once.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Burst {
    /// Seconds since the start of the cycle. Must be less than the duration.
    pub time: f32,
    pub count: u32,
}

/// Animates an image that holds a grid of frames, read left to right, then top
/// to bottom.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Flipbook {
    pub columns: u32,
    pub rows: u32,
    pub play: FlipbookPlay,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FlipbookPlay {
    /// Plays all frames once during the particle's life.
    OverLifetime,
    /// Repeats at this many frames per second.
    Loop(f32),
    /// Every particle keeps one random frame.
    RandomFrame,
}

/// Everything about an emitter that can be saved.
///
/// Distances, speeds and forces grow with the scale of the emitter's transform,
/// so scaling the emitter scales the whole effect.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct EmitterSettings {
    /// Particles per second.
    pub rate: f32,
    pub bursts: Vec<Burst>,
    /// Seconds of emission per cycle.
    pub duration: f32,
    pub looping: bool,
    /// Start as soon as the emitter exists.
    pub autoplay: bool,
    /// Seconds to simulate in advance, so that the effect starts out complete.
    pub prewarm: f32,
    /// Despawn the entity once emission has ended and all particles are gone.
    pub despawn_when_finished: bool,
    /// No new particles appear while this many are alive.
    pub max_particles: u32,
    /// The same seed always gives the same particles. `None` derives it from
    /// the entity, so that copies of an effect look different.
    pub seed: Option<u64>,

    /// Keep particles in the X/Y plane, at the emitter's Z.
    pub flat: bool,
    pub shape: Shape,
    /// Use only the rim of a circle or cone, or the surface of a sphere.
    pub from_edge: bool,
    pub space: Space,

    /// Seconds.
    pub lifetime: Span,
    pub speed: Span,
    /// Acceleration along the world's axes.
    pub gravity: Vec3,
    /// How strongly the air slows particles down. 0 is none.
    pub drag: f32,
    /// Speed of the air along the world's axes. Has no effect without drag.
    pub wind: Vec3,
    /// Strength of random swirling.
    pub turbulence: f32,
    /// Size of the swirls.
    pub turbulence_size: f32,
    /// Draws streaks along the movement, as long as the way covered in this many
    /// seconds. Zero draws squares.
    pub stretch: f32,

    pub size: Span,
    /// Multiplies the size.
    pub size_curve: Curve<f32>,
    /// Linear color and opacity. See [`real_engine::render::srgb`].
    pub color: Curve<Vec4>,
    /// Every particle picks one of these and multiplies its color with it.
    pub tints: Vec<Vec4>,
    /// Multiplies the color, without the opacity.
    pub brightness: Span,
    /// Angle at birth, in radians.
    pub rotation: Span,
    /// Radians per second.
    pub spin: Span,
    /// How fast particles turn over like falling paper, in radians per second.
    pub flutter: Span,
    /// Turns half of the particles around, left to right, so that a picture
    /// does not repeat as visibly.
    pub mirror: bool,
    /// What particles look like. An image of your own replaces it.
    pub picture: Picture,
    pub blend: Blend,
    /// Fades particles out over this distance where they meet solid things.
    /// Only in 3D.
    pub soft: f32,
    /// How much the scene's light falls on particles, over their life: 0 shows
    /// their own color, 1 shades them like smoke. Only in 3D.
    pub light: Curve<f32>,
    pub flipbook: Option<Flipbook>,
}

impl Default for EmitterSettings {
    fn default() -> Self {
        Self {
            rate: 20.0,
            bursts: Vec::new(),
            duration: 1.0,
            looping: true,
            autoplay: true,
            prewarm: 0.0,
            despawn_when_finished: false,
            max_particles: 1000,
            seed: None,
            flat: false,
            shape: Shape::Point,
            from_edge: false,
            space: Space::World,
            lifetime: 1.0.into(),
            speed: 1.0.into(),
            gravity: Vec3::ZERO,
            drag: 0.0,
            wind: Vec3::ZERO,
            turbulence: 0.0,
            turbulence_size: 1.0,
            stretch: 0.0,
            size: 0.2.into(),
            size_curve: Curve::constant(1.0),
            color: Curve::constant(Vec4::ONE),
            tints: Vec::new(),
            brightness: 1.0.into(),
            rotation: 0.0.into(),
            spin: 0.0.into(),
            flutter: 0.0.into(),
            mirror: false,
            picture: Picture::Dot,
            blend: Blend::Alpha,
            soft: 0.0,
            light: Curve::constant(0.0),
            flipbook: None,
        }
    }
}

impl EmitterSettings {
    /// Keeps particles in the X/Y plane, at the emitter's Z.
    pub fn in_2d(mut self) -> Self {
        self.flat = true;
        self
    }

    /// Plays one cycle, then despawns the entity.
    pub fn once(mut self) -> Self {
        self.looping = false;
        self.despawn_when_finished = true;
        self
    }
}
