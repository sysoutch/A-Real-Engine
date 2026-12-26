//! How often pictures are drawn. Without a limit a program draws as many as the
//! display shows, which on a fast one is a lot of work for nothing.

use std::time::Duration;

use bevy_ecs::prelude::Resource;
use web_time::Instant;

/// How many pictures a second a game draws at most. 0 is as many as the display
/// shows. Can be changed while the game runs.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameRate {
    pub most: u32,
    /// The same while another window is in front. In a browser this has no
    /// effect, because browsers stop hidden pages themselves.
    pub in_background: u32,
}

impl FrameRate {
    /// What counts now. 0 is no limit.
    pub fn now(&self, in_front: bool) -> u32 {
        match (in_front, self.most, self.in_background) {
            (true, most, _) | (false, most, 0) => most,
            (false, 0, behind) => behind,
            (false, most, behind) => most.min(behind),
        }
    }
}

/// Keeps pictures apart, so that there are not more than wanted.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pacer {
    /// When the last one was due.
    last: Option<Instant>,
}

impl Pacer {
    /// How long to wait until the next picture, with `rate` pictures a second.
    /// `None` is no wait. A display that is not faster than that sets the pace
    /// itself: waiting here as well would miss some of its turns.
    pub fn wait(&self, now: Instant, rate: f32, display: Option<f32>) -> Option<Duration> {
        if rate <= 0.0 || display.is_some_and(|display| display <= rate + 1.0) {
            return None;
        }
        let due = self.last? + Duration::from_secs_f32(1.0 / rate);
        due.checked_duration_since(now)
            .filter(|left| !left.is_zero())
    }

    /// Call it when a picture begins.
    pub fn drawn(&mut self, now: Instant, rate: f32) {
        let ideal = self
            .last
            .filter(|_| rate > 0.0)
            .map(|last| last + Duration::from_secs_f32(1.0 / rate));
        // Counted from when it was due, small delays do not add up. After a
        // long one, nothing is made up for.
        let close = |ideal: &Instant| {
            let apart =
                now.saturating_duration_since(*ideal) + ideal.saturating_duration_since(now);
            apart.as_secs_f32() < 0.9 / rate
        };
        self.last = Some(ideal.filter(close).unwrap_or(now));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many pictures there are in ten seconds, on a computer that comes by
    /// every `step` milliseconds.
    fn pictures(rate: f32, step: f32) -> usize {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        let looks = (10_000.0 / step) as u32;
        (0..looks)
            .map(|look| start + Duration::from_secs_f32(look as f32 * step / 1000.0))
            .filter(|now| {
                let ready = pacer.wait(*now, rate, None).is_none();
                if ready {
                    pacer.drawn(*now, rate);
                }
                ready
            })
            .count()
    }

    #[test]
    fn there_are_as_many_pictures_as_wanted() {
        for (rate, step) in [(60.0, 1.0), (60.0, 6.99), (30.0, 6.99), (5.0, 3.0)] {
            let (found, wanted) = (pictures(rate, step) as f32, rate * 10.0);
            assert!(
                (found - wanted).abs() <= wanted * 0.02 + 1.0,
                "{found} of {wanted}"
            );
        }
        assert_eq!(pictures(0.0, 10.0), 1000, "no limit");
    }

    #[test]
    fn a_slow_display_sets_the_pace_itself() {
        let now = Instant::now();
        let mut pacer = Pacer::default();
        pacer.drawn(now, 60.0);
        assert!(pacer.wait(now, 60.0, Some(59.94)).is_none());
        assert!(pacer.wait(now, 60.0, Some(144.0)).is_some());
    }

    #[test]
    fn a_higher_rate_counts_at_once() {
        let start = Instant::now();
        let mut pacer = Pacer::default();
        pacer.drawn(start, 2.0);
        let later = start + Duration::from_millis(20);
        assert!(pacer.wait(later, 2.0, None).is_some());
        assert!(pacer.wait(later, 60.0, None).is_none());
    }

    #[test]
    fn another_window_in_front_slows_a_game_down() {
        let rate = FrameRate {
            most: 60,
            in_background: 15,
        };
        assert_eq!((rate.now(true), rate.now(false)), (60, 15));
        assert_eq!(FrameRate::default().now(false), 0);
        let always = FrameRate {
            in_background: 0,
            ..rate
        };
        assert_eq!(always.now(false), 60);
    }
}
