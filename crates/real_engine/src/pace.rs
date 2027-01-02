//! How often pictures are drawn. Without a limit a program draws as many as the
//! display shows, which on a fast one is a lot of work for nothing.

use std::collections::VecDeque;
use std::time::Duration;

use bevy_ecs::prelude::Resource;
use web_time::Instant;

use crate::time::Time;

/// How many pictures a second a game draws at most. 0 is as many as the display
/// shows, or as the computer can with `free`. Can be changed while the game runs.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FrameRate {
    pub most: u32,
    /// The same while another window is in front. In a browser this has no
    /// effect, because browsers stop hidden pages themselves.
    pub in_background: u32,
    /// The same while the game is paused: its time stands still, or a script said so
    /// with `rests`. A still picture behind a menu needs no more.
    pub in_pause: u32,
    /// The game paused itself, though its time goes on for the engine.
    pub rests: bool,
    /// Pictures are shown as soon as they are ready, also in the middle of a turn of the
    /// display. That is as fast as the computer can, and the mouse is answered sooner, but
    /// fast movement can show a horizontal tear. Browsers always wait for the display.
    pub free: bool,
}

impl FrameRate {
    /// What counts now: the lowest limit that applies. 0 is no limit.
    pub fn now(&self, in_front: bool, time: &Time) -> u32 {
        let behind = if in_front { 0 } else { self.in_background };
        let paused = if self.is_paused(time) {
            self.in_pause
        } else {
            0
        };
        let limits = [self.most, behind, paused];
        limits
            .into_iter()
            .filter(|most| *most > 0)
            .min()
            .unwrap_or(0)
    }

    pub fn is_paused(&self, time: &Time) -> bool {
        self.rests || time.stands_still()
    }
}

/// The rate nearest to `rate` that a display can show evenly: each picture for the same
/// number of its turns. 60 pictures on a display with 144 turns would stay for 2 turns, then
/// 3, then 2, which looks choppy however fast the computer is. 72 all stay for 2.
pub fn even_rate(rate: f32, display: Option<f32>) -> f32 {
    /// So much slower than wanted, as a part of a turn, is still taken.
    const SLOWER: f32 = 0.3;
    match display {
        Some(display) if rate > 0.0 && display > 0.0 => {
            display / (display / rate + SLOWER).floor().max(1.0)
        }
        _ => rate,
    }
}

/// Waits until the display begins its next turn, so that a picture that is made then
/// always has the same time to get ready. Returns at once where that is not known.
#[cfg(not(target_arch = "wasm32"))]
pub fn wait_for_display() {
    #[cfg(windows)]
    {
        #[link(name = "dwmapi")]
        extern "system" {
            fn DwmFlush() -> i32;
        }
        // Takes nothing and only waits.
        unsafe { DwmFlush() };
    }
}

/// How much time a game goes on with each picture. The clock is read when the computer gets
/// to it, now a little early and then a little late, but the display shows pictures evenly.
/// With the time of the clock, everything that moves would tremble.
#[derive(Debug, Clone, Copy, Default)]
pub struct Steady {
    /// What the clock is ahead of the game, in seconds.
    owed: f32,
}

impl Steady {
    /// `delta` is what the clock says, and `rate` how many pictures are shown a second.
    pub fn step(&mut self, delta: f32, rate: Option<f32>) -> f32 {
        /// Further away than this part of a picture it is something else, such as a
        /// computer that cannot keep up.
        const NEAR: f32 = 0.35;
        const MOST_TURNS: f32 = 6.0;
        let passed = delta + self.owed;
        if let Some(rate) = rate.filter(|rate| *rate > 0.0) {
            let turns = (passed * rate).round().max(1.0);
            let even = turns / rate;
            if turns <= MOST_TURNS && (passed - even).abs() * rate < NEAR {
                self.owed = passed - even;
                return even;
            }
        }
        self.owed = 0.0;
        passed.max(0.0)
    }
}

/// Finds out how fast a display is where nothing says it, such as in a browser, from how
/// often the program is called.
#[derive(Debug, Clone, Default)]
pub struct Beat {
    last: Option<Instant>,
    apart: VecDeque<f32>,
}

impl Beat {
    const LOOKED_AT: usize = 31;

    /// Call it on each turn of the display, also if nothing is drawn.
    pub fn turn(&mut self, now: Instant) {
        if let Some(last) = self.last.replace(now) {
            self.apart
                .push_back(now.saturating_duration_since(last).as_secs_f32());
            if self.apart.len() > Self::LOOKED_AT {
                self.apart.pop_front();
            }
        }
    }

    /// Turns a second, once enough of them were seen.
    pub fn rate(&self) -> Option<f32> {
        if self.apart.len() < Self::LOOKED_AT {
            return None;
        }
        // Single late ones do not matter in the middle of all, and the mean of those near
        // it is finer than the clock of a browser.
        let mut sorted: Vec<f32> = self.apart.iter().copied().collect();
        sorted.sort_by(f32::total_cmp);
        let middle = sorted[sorted.len() / 2];
        let near = sorted
            .iter()
            .filter(|it| (**it - middle).abs() < middle * 0.3);
        let (sum, count) = near.fold((0.0, 0.0), |(sum, count), it| (sum + it, count + 1.0));
        (sum > 0.0).then_some(count / sum)
    }
}

/// Keeps pictures apart, so that there are not more than wanted.
#[derive(Debug, Clone, Copy, Default)]
pub struct Pacer {
    /// When the last one was due.
    last: Option<Instant>,
}

impl Pacer {
    /// Call it when a picture begins that waited for the display.
    pub fn drawn_with_display(&mut self, now: Instant) {
        self.last = Some(now);
    }

    /// As [`Self::wait`], but ends in the middle of the turn before, for
    /// [`wait_for_display`] to do the rest. `rate` is one of [`even_rate`].
    pub fn wait_before_turn(&self, now: Instant, rate: f32, display: f32) -> Option<Duration> {
        let left = self.wait(now, rate, Some(display))?;
        left.checked_sub(Duration::from_secs_f32(0.5 / display))
            .filter(|left| !left.is_zero())
    }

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
    fn every_picture_stays_for_the_same_number_of_turns() {
        for (rate, display, wanted) in [
            (60.0, 143.0, 71.5),
            (60.0, 144.0, 72.0),
            (60.0, 120.0, 60.0),
            (60.0, 165.0, 55.0),
            (60.0, 90.0, 90.0),
            (60.0, 59.94, 59.94),
            (30.0, 60.0, 30.0),
            (0.0, 144.0, 0.0),
        ] {
            assert_eq!(
                even_rate(rate, Some(display)),
                wanted,
                "{rate} on {display}"
            );
        }
        assert_eq!(even_rate(60.0, None), 60.0);
    }

    #[test]
    fn time_goes_on_evenly_and_none_is_lost() {
        let mut steady = Steady::default();
        let (rate, each) = (72.0, 1.0 / 72.0);
        let late = [0.0f32, 0.002, -0.001, 0.0015, -0.002, 0.0];
        let (mut clock, mut game) = (0.0, 0.0);
        for turn in 0..600 {
            let delta = each + late[(turn + 1) % 6] - late[turn % 6];
            let step = steady.step(delta, Some(rate));
            assert!((step - each).abs() < 1e-6, "{step}");
            clock += delta;
            game += step;
        }
        assert!((clock - game).abs() < 0.005);
        // A picture that came too late counts for two, and a slow computer is left alone.
        assert!((steady.step(each * 2.0, Some(rate)) - each * 2.0).abs() < 1e-6);
        assert!((Steady::default().step(0.021, Some(rate)) - 0.021).abs() < 1e-6);
        assert_eq!(Steady::default().step(0.3, None), 0.3);
    }

    #[test]
    fn a_browser_shows_how_fast_its_display_is() {
        let mut beat = Beat::default();
        let mut now = Instant::now();
        for turn in 0..40 {
            beat.turn(now);
            let late = if turn % 9 == 0 { 2.0 } else { 1.0 };
            now += Duration::from_secs_f32(late / 144.0);
        }
        assert!((beat.rate().unwrap() - 144.0).abs() < 1.0);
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
            ..Default::default()
        };
        let time = Time::default();
        assert_eq!((rate.now(true, &time), rate.now(false, &time)), (60, 15));
        assert_eq!(FrameRate::default().now(false, &time), 0);
        let always = FrameRate {
            in_background: 0,
            ..rate
        };
        assert_eq!(always.now(false, &time), 60);
    }

    #[test]
    fn a_paused_game_slows_down_but_not_for_a_short_stop() {
        let rate = FrameRate {
            in_pause: 30,
            ..Default::default()
        };
        let mut time = Time::default();
        time.scale = 0.0;
        // A blow that stops everything for a moment.
        time.begin_frame(0.1);
        assert_eq!(rate.now(true, &time), 0);
        (0..3).for_each(|_| time.begin_frame(0.1));
        assert_eq!(rate.now(true, &time), 30);
        time.scale = 1.0;
        time.begin_frame(0.1);
        assert_eq!(rate.now(true, &time), 0);
        // One that pauses itself, at once. A lower limit stays.
        let rests = FrameRate {
            rests: true,
            most: 20,
            ..rate
        };
        assert_eq!(rests.now(true, &time), 20);
    }
}
