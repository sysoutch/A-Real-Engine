//! What makes sound: when it starts and ends, and recorded sound.

use std::ops::Range;
use std::sync::Arc;

use super::param::Param;
use super::{Block, Moment, Samples, BLOCK};

/// When something sounds, in seconds.
#[derive(Default)]
pub(super) struct Span {
    start: Option<f64>,
    stop: Option<f64>,
    /// It has ended, and that was not told yet.
    pub is_over: bool,
}

impl Span {
    pub fn start(&mut self, when: f64) {
        self.start = Some(when);
    }

    pub fn has_start(&self) -> bool {
        self.start.is_some()
    }

    pub fn stop(&mut self, when: f64) {
        self.stop = Some(when);
    }

    /// Which samples of the block sound.
    pub fn part(&mut self, moment: &Moment) -> Option<Range<usize>> {
        let place = |time: f64| ((time - moment.time) * moment.rate - 1e-6).ceil();
        let start = place(self.start?);
        if start >= BLOCK as f64 || self.is_over {
            return None;
        }
        let stop = self.stop.map_or(f64::INFINITY, place);
        self.is_over = stop <= BLOCK as f64;
        let part = start.max(0.0) as usize..stop.clamp(0.0, BLOCK as f64) as usize;
        (part.start < part.end).then_some(part)
    }
}

#[derive(Default)]
pub(super) struct Player {
    pub samples: Option<Arc<Samples>>,
    pub span: Span,
    pub looping: bool,
    /// In seconds. The whole sound if the end is not after the start.
    pub loop_from: f64,
    pub loop_to: f64,
    /// In samples of the sound.
    place: f64,
    /// Samples of the sound that it still plays.
    left: Option<f64>,
}

impl Player {
    pub fn start(&mut self, when: f64, offset: f64, duration: Option<f64>) {
        let rate = self.samples.as_ref().map_or(1.0, |samples| samples.rate);
        // Not between two samples, which would sound duller.
        self.place = (offset.max(0.0) * rate).round();
        self.left = duration.map(|seconds| seconds.max(0.0) * rate);
        self.span.start(when);
    }

    /// `params` are the speed and the detuning in hundredths of a halftone.
    pub fn process(&mut self, moment: &Moment, params: &mut [Param], out: &mut Block) {
        let Some(part) = self.span.part(moment) else {
            return;
        };
        let Some(samples) = self.samples.clone() else {
            return;
        };
        let length = samples.channels[0].len() as f64;
        let times = (params[1].now(moment.time) / 1200.0).exp2();
        let speed = (params[0].now(moment.time) * times) as f64;
        let step = speed * samples.rate / moment.rate;
        let (mut from, mut to) = (self.loop_from * samples.rate, self.loop_to * samples.rate);
        to = to.min(length);
        if from < 0.0 || from >= to {
            (from, to) = (0.0, length);
        }
        let channels = samples.channels.len().min(2);
        let block = out.start(channels);
        for at in part {
            if self.looping && to > from {
                if self.place >= to {
                    self.place = from + (self.place - from) % (to - from);
                } else if step < 0.0 && self.place < from {
                    self.place = to - (from - self.place) % (to - from);
                }
            }
            let is_past = self.place >= length || self.place < 0.0;
            if is_past || self.left.is_some_and(|left| left <= 0.0) {
                self.span.is_over = true;
                break;
            }
            let index = self.place as usize;
            let share = (self.place - index as f64) as f32;
            let next = match self.looping && (index + 1) as f64 >= to {
                true => from as usize,
                false => index + 1,
            };
            for (channel, block) in samples.channels.iter().zip(block.iter_mut()) {
                let value = channel[index];
                let next = channel.get(next).copied().unwrap_or(0.0);
                block[at] = value + (next - value) * share;
            }
            self.place += step;
            if let Some(left) = &mut self.left {
                *left -= step.abs();
            }
        }
    }
}
