//! Movements of a model's parts and bones over time.

use glam::{Quat, Vec4};

use crate::transform::Transform;

/// How to get from one key to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Interpolation {
    Step,
    Linear,
    /// Every key has three values: the slope before it, its value, and the
    /// slope after it.
    Smooth,
}

/// A value that changes over time.
#[derive(Debug, Clone)]
pub struct Keys {
    times: Vec<f32>,
    values: Vec<Vec4>,
    interpolation: Interpolation,
}

impl Keys {
    /// `None` unless there is a value for every time and the times go up.
    pub fn new(times: Vec<f32>, values: Vec<Vec4>, interpolation: Interpolation) -> Option<Self> {
        let each = if interpolation == Interpolation::Smooth {
            3
        } else {
            1
        };
        let usable = !times.is_empty()
            && values.len() == times.len() * each
            && times.iter().all(|time| time.is_finite())
            && times.is_sorted()
            && values.iter().all(|value| value.is_finite());
        usable.then_some(Self {
            times,
            values,
            interpolation,
        })
    }

    pub fn times(&self) -> &[f32] {
        &self.times
    }

    /// Three for each time with [`Interpolation::Smooth`], otherwise one.
    pub fn values(&self) -> &[Vec4] {
        &self.values
    }

    pub fn interpolation(&self) -> Interpolation {
        self.interpolation
    }

    fn at(&self, time: f32, mix: impl Fn(Vec4, Vec4, f32) -> Vec4) -> Vec4 {
        let smooth = self.interpolation == Interpolation::Smooth;
        let value = |index: usize| match smooth {
            true => self.values[index * 3 + 1],
            false => self.values[index],
        };
        let next = self.times.partition_point(|&key| key <= time);
        if next == 0 || next == self.times.len() {
            return value(next.saturating_sub(1));
        }
        let last = next - 1;
        let span = self.times[next] - self.times[last];
        let part = (time - self.times[last]) / span;
        match self.interpolation {
            Interpolation::Step => value(last),
            Interpolation::Linear => mix(value(last), value(next), part),
            Interpolation::Smooth => {
                let leave = self.values[last * 3 + 2] * span;
                let arrive = self.values[next * 3] * span;
                let (p2, p3) = (part * part, part * part * part);
                value(last) * (2.0 * p3 - 3.0 * p2 + 1.0)
                    + leave * (p3 - 2.0 * p2 + part)
                    + value(next) * (3.0 * p2 - 2.0 * p3)
                    + arrive * (p3 - p2)
            }
        }
    }
}

/// How one part of a model moves. What is `None` stays as it is.
#[derive(Debug, Clone, Default)]
pub struct Track {
    /// The name of the part. The same movement fits all models that use the
    /// same names.
    pub node: String,
    pub translation: Option<Keys>,
    pub rotation: Option<Keys>,
    pub scale: Option<Keys>,
}

impl Track {
    /// Puts the part where it is at this time.
    pub fn apply(&self, time: f32, to: &mut Transform) {
        let straight = |a: Vec4, b: Vec4, part| a.lerp(b, part);
        let turn = |a, b, part| Quat::from_vec4(a).slerp(Quat::from_vec4(b), part).into();
        if let Some(keys) = &self.translation {
            to.translation = keys.at(time, straight).truncate();
        }
        if let Some(keys) = &self.rotation {
            let rotation = Quat::from_vec4(keys.at(time, turn));
            if rotation.length_squared() > 0.0 {
                to.rotation = rotation.normalize();
            }
        }
        if let Some(keys) = &self.scale {
            to.scale = keys.at(time, straight).truncate();
        }
    }

    fn keys(&mut self) -> impl Iterator<Item = &mut Keys> {
        [&mut self.translation, &mut self.rotation, &mut self.scale]
            .into_iter()
            .flatten()
    }
}

/// A movement such as walking.
#[derive(Debug, Clone, Default)]
pub struct AnimationClip {
    /// In seconds.
    pub duration: f32,
    pub tracks: Vec<Track>,
}

impl AnimationClip {
    /// Starts at the first key, because many programs leave a gap before it.
    pub fn new(mut tracks: Vec<Track>) -> Self {
        let mut start = f32::INFINITY;
        let mut end = f32::NEG_INFINITY;
        for keys in tracks.iter_mut().flat_map(Track::keys) {
            start = start.min(keys.times[0]);
            end = end.max(keys.times[keys.times.len() - 1]);
        }
        for keys in tracks.iter_mut().flat_map(Track::keys) {
            keys.times.iter_mut().for_each(|time| *time -= start);
        }
        Self {
            duration: (end - start).max(0.0),
            tracks,
        }
    }
}
