use bevy_ecs::prelude::Resource;

/// Longest frame the simulation will try to catch up on. Anything longer (a
/// breakpoint, a dragged window) is dropped instead of causing a burst of steps.
const MAX_FRAME: f32 = 0.25;
/// A shorter stop, such as that of a heavy blow, is no pause.
const SHORT_STOP: f32 = 0.25;

#[derive(Resource, Debug, Clone)]
pub struct Time {
    /// Scaled seconds since the last frame. Zero while paused.
    pub delta: f32,
    /// Unscaled seconds since the last frame.
    pub real_delta: f32,
    /// Scaled seconds since startup.
    pub elapsed: f64,
    /// Seconds per fixed step.
    pub fixed_delta: f32,
    pub scale: f32,
    pub paused: bool,
    pub frame: u64,
    accumulator: f32,
    /// Real seconds since the time stopped.
    stopped: f32,
}

impl Default for Time {
    fn default() -> Self {
        Self {
            delta: 0.0,
            real_delta: 0.0,
            elapsed: 0.0,
            fixed_delta: 1.0 / 60.0,
            scale: 1.0,
            paused: false,
            frame: 0,
            accumulator: 0.0,
            stopped: 0.0,
        }
    }
}

impl Time {
    /// How far the current frame is between the last two fixed steps, in 0..1.
    /// Used to draw physics objects smoothly.
    pub fn fixed_alpha(&self) -> f32 {
        (self.accumulator / self.fixed_delta).clamp(0.0, 1.0)
    }

    /// Whether the game is paused: its time has stood still for a moment.
    pub fn stands_still(&self) -> bool {
        self.stopped > SHORT_STOP
    }

    pub(crate) fn begin_frame(&mut self, real_delta: f32) {
        self.real_delta = real_delta.clamp(0.0, MAX_FRAME);
        self.delta = if self.paused {
            0.0
        } else {
            self.real_delta * self.scale.max(0.0)
        };
        self.stopped = match self.paused || self.scale <= 0.0 {
            true => self.stopped + self.real_delta,
            false => 0.0,
        };
        self.elapsed += self.delta as f64;
        self.accumulator += self.delta;
        self.frame += 1;
    }

    pub(crate) fn take_fixed_step(&mut self) -> bool {
        if self.accumulator < self.fixed_delta {
            return false;
        }
        self.accumulator -= self.fixed_delta;
        true
    }
}
