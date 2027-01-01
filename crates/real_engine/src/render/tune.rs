//! Watches how fast the game runs, and makes the picture cheaper when the
//! computer cannot keep up: first with a smaller picture, then with a lower
//! quality level. Phones go the other way: they start low, and up while there
//! is room.

use bevy_ecs::prelude::*;

use super::{Camera, Projection, Quality};
use crate::pace::FrameRate;
use crate::time::Time;
use crate::window::WindowState;

/// The shares of the usual width and height that the picture gets smaller to.
const SHARES: [f32; 5] = [1.0, 0.9, 0.8, 0.7, 0.6];
/// What phones start with.
const PHONE_SHARE: f32 = 0.7;
/// It never gets smaller than this share of the window.
const SMALLEST: f32 = 0.5;
/// Seconds that are looked at together. One slow picture among many, such as
/// when something is loaded, does not count.
const STRETCH: f32 = 1.0;
/// Slow stretches in a row until the quality level goes down.
const SLOW: u32 = 3;
/// Below so many pictures a second nobody can play, and one stretch is enough.
const HOPELESS: f32 = 25.0;
/// The pictures a second that a smaller picture is meant to bring.
const GOAL: f32 = 60.0;
/// Games with a lower limit are measured against that limit.
const FULL_RATE: u32 = 60;
/// A little more than [`Quality::SLOWEST`], for what counts as fast again.
const FAST: f32 = 55.0;
/// How many seconds it has to be fast before a larger picture is tried. For one
/// that was too much, twice as many each time.
const TRY_AFTER: f32 = 10.0;
const LONGEST_WAIT: f32 = 320.0;
/// For so many seconds, getting slow is put down to the larger picture.
const TRIAL: f32 = 30.0;
/// Smaller pictures have to be this much faster, or they are of no use: then
/// it is not the graphics card that is slow.
const WORTH_IT: f32 = 1.1;

/// What to do about it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Decision {
    /// Draw this share of the usual width and height.
    Share(f32),
    /// Go down one level, with this share.
    Lower(f32),
    /// Go up one level.
    Higher,
}

/// What has been seen since the start, or since it was turned on.
pub(crate) struct Watched {
    /// Since the last decision or judgement.
    seconds: f32,
    pictures: u32,
    slow_pictures: u32,
    /// The first stretch builds programs and loads things, which says nothing
    /// about how fast the game will run.
    settled: bool,
    /// Whether the last change just happened. Its first pictures do not count.
    changed: bool,
    slow: u32,
    fast: f32,
    /// How fast it was before the picture got smaller.
    before: Option<f32>,
    /// A smaller picture did not help.
    useless: bool,
    /// The share that was tried and was too much, and how long to wait before
    /// it is tried again.
    too_large: Option<f32>,
    wait: f32,
    /// Seconds since a larger picture was tried.
    trial: Option<f32>,
    /// Whether it may go up a level when the whole picture is fast.
    climbs: bool,
    /// Seconds since it went up a level.
    climbed: Option<f32>,
}

impl Default for Watched {
    fn default() -> Self {
        Self {
            seconds: 0.0,
            pictures: 0,
            slow_pictures: 0,
            settled: false,
            changed: false,
            slow: 0,
            fast: 0.0,
            before: None,
            useless: false,
            too_large: None,
            wait: TRY_AFTER,
            trial: None,
            climbs: false,
            climbed: None,
        }
    }
}

impl Watched {
    /// Counts one picture. `share` is what is drawn now, `usual` the resolution
    /// that goes with the level, or none if it must stay.
    fn see(&mut self, delta: f32, share: f32, usual: Option<f32>) -> Option<Decision> {
        self.seconds += delta;
        self.pictures += 1;
        self.slow_pictures += (delta > 1.0 / Quality::SLOWEST) as u32;
        let stretch = match (self.settled, self.changed) {
            (false, _) => Quality::PATIENCE,
            (true, true) => STRETCH * 0.5,
            (true, false) => STRETCH,
        };
        if self.seconds < stretch {
            return None;
        }
        let rate = self.pictures as f32 / self.seconds;
        let slow = rate < Quality::SLOWEST && self.slow_pictures * 2 > self.pictures;
        let seconds = std::mem::take(&mut self.seconds);
        (self.pictures, self.slow_pictures) = (0, 0);
        if !std::mem::replace(&mut self.settled, true) || std::mem::take(&mut self.changed) {
            return None;
        }
        if let Some(since) = &mut self.climbed {
            *since += seconds;
            if slow {
                // One level too many. It stays below from now on.
                (self.climbed, self.climbs) = (None, false);
                (self.slow, self.fast, self.changed) = (0, 0.0, true);
                return Some(Decision::Lower(share));
            }
            if *since >= TRIAL {
                self.climbed = None;
            }
        }
        if let Some(since) = &mut self.trial {
            *since += seconds;
            if *since >= TRIAL {
                self.trial = None;
                if self.too_large.is_some_and(|large| share >= large) {
                    (self.too_large, self.wait) = (None, TRY_AFTER);
                }
            }
        }
        let decision = match slow {
            true => self.slow_down(rate, share, usual),
            false => self.speed_up(rate, seconds, share, usual),
        };
        if decision.is_some() {
            (self.slow, self.fast, self.changed) = (0, 0.0, true);
        }
        decision
    }

    fn slow_down(&mut self, rate: f32, share: f32, usual: Option<f32>) -> Option<Decision> {
        self.slow += 1;
        self.fast = 0.0;
        if self.trial.take().is_some() {
            // Back to what was fast enough.
            self.wait = (self.wait * 2.0).min(LONGEST_WAIT);
            self.too_large = Some(share);
            let before = SHARES.into_iter().find(|next| *next < share - 0.01);
            return before.map(Decision::Share);
        }
        let smaller = usual.filter(|_| !self.useless).and_then(|usual| {
            // The work goes with the number of pixels, which is the square.
            let wanted = share * (rate / GOAL).sqrt();
            let allowed = |next: &f32| *next < share - 0.01 && *next * usual >= SMALLEST;
            let mut shares = SHARES.into_iter().filter(allowed);
            let smallest = shares.clone().next_back();
            shares.find(|next| *next <= wanted).or(smallest)
        });
        if let Some(smaller) = smaller {
            self.before.get_or_insert(rate);
            return Some(Decision::Share(smaller));
        }
        if self.slow < SLOW && rate >= HOPELESS {
            return None;
        }
        // As small as it gets, and still slow. If that was for nothing, the
        // picture may as well be sharp.
        let helped = self
            .before
            .take()
            .is_none_or(|before| rate > before * WORTH_IT);
        if !helped {
            self.useless = true;
            return Some(Decision::Lower(1.0));
        }
        Some(Decision::Lower(share))
    }

    fn speed_up(
        &mut self,
        rate: f32,
        seconds: f32,
        share: f32,
        usual: Option<f32>,
    ) -> Option<Decision> {
        self.slow = 0;
        if rate < FAST {
            self.fast = 0.0;
            return None;
        }
        self.fast += seconds;
        if share >= 1.0 {
            self.before = None;
        }
        let mut shares = SHARES.into_iter().rev();
        let larger = usual.and_then(|_| shares.find(|next| *next > share + 0.01));
        let Some(larger) = larger else {
            let ready = self.climbs && self.climbed.is_none() && self.fast >= TRY_AFTER;
            return ready.then(|| {
                self.climbed = Some(0.0);
                Decision::Higher
            });
        };
        let wait = match self.too_large {
            Some(large) if larger >= large => self.wait,
            _ => TRY_AFTER,
        };
        if self.fast < wait {
            return None;
        }
        self.trial = Some(0.0);
        Some(Decision::Share(larger))
    }
}

/// Makes the picture cheaper when the computer cannot keep up.
pub(crate) fn tune_quality(
    time: Res<Time>,
    cameras: Query<&Camera>,
    rate: Res<FrameRate>,
    window: Res<WindowState>,
    mut quality: ResMut<Quality>,
    mut watched: Local<Option<Watched>>,
) {
    let chosen = quality.has_own_resolution();
    let deep =
        |camera: &Camera| camera.sky || matches!(camera.projection, Projection::Perspective { .. });
    let flat = !cameras.is_empty() && !cameras.iter().any(deep);
    if quality.flat != flat {
        // From a flat menu into a 3D level, for example.
        quality.flat = flat;
        *watched = None;
    }
    let starts_anew = !quality.auto_tune || chosen || watched.is_none();
    let first = match quality.starts_low && quality.auto_tune && !chosen && !flat {
        true => PHONE_SHARE,
        false => 1.0,
    };
    if starts_anew && quality.auto_resolution != first {
        quality.auto_resolution = first;
    }
    if !quality.auto_tune {
        *watched = None;
        return;
    }
    let in_pause = rate.in_pause > 0 && rate.is_paused(&time);
    if in_pause || !window.focused && rate.in_background > 0 {
        // Slow on purpose.
        return;
    }
    // A flat game is hardly faster with fewer pixels, and would lose its sharp
    // pictures. Only a phone that is too slow may try it.
    let scales = !chosen && (quality.starts_low || !cameras.is_empty() && !flat);
    let usual = scales.then(|| quality.resolution());
    let usual = usual.map(|now| now / quality.auto_resolution);
    let climbs = quality.starts_low;
    let watched = watched.get_or_insert_with(|| Watched {
        climbs,
        ..Default::default()
    });
    // With a limit, a game that reaches it is as fast as it can be.
    let delta = match rate.most {
        most @ 1..FULL_RATE => time.real_delta * most as f32 / FULL_RATE as f32,
        _ => time.real_delta,
    };
    let share = match watched.see(delta, quality.auto_resolution, usual) {
        None => return,
        Some(Decision::Share(share)) => share,
        Some(Decision::Higher) => {
            match quality.level.higher() {
                Some(higher) => {
                    log::info!("the game is fast: quality goes up to {higher:?}");
                    quality.level = higher;
                }
                None => (watched.climbs, watched.climbed) = (false, None),
            }
            return;
        }
        Some(Decision::Lower(share)) => {
            if let Some(lower) = quality.level.lower() {
                log::info!("the game is slow: quality goes down to {lower:?}");
                quality.level = lower;
            }
            share
        }
    };
    if share != quality.auto_resolution {
        log::info!("resolution of the picture: {:.0} %", share * 100.0);
        quality.auto_resolution = share;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays for some seconds on a computer that needs `time(share, lowered)`
    /// for a picture. Gives all decisions with their time.
    fn play(seconds: f32, time: impl Fn(f32, u32) -> f32) -> Vec<(f32, Decision)> {
        let mut watched = Watched::default();
        let (mut now, mut share, mut lowered) = (0.0, 1.0, 0);
        let mut decisions = Vec::new();
        while now < seconds {
            let delta = time(share, lowered).max(1.0 / 60.0);
            now += delta;
            if let Some(decision) = watched.see(delta, share, Some(1.0)) {
                decisions.push((now, decision));
                match decision {
                    Decision::Share(next) => share = next,
                    Decision::Lower(next) => {
                        share = next;
                        lowered += 1;
                    }
                    Decision::Higher => unreachable!("only phones go up"),
                }
            }
        }
        decisions
    }

    #[test]
    fn a_fast_computer_keeps_the_whole_picture() {
        assert_eq!(play(600.0, |_, _| 0.01), []);
    }

    #[test]
    fn a_slow_graphics_card_gets_a_smaller_picture() {
        let decisions = play(600.0, |share, _| 0.002 + 0.024 * share * share);
        assert!(matches!(decisions[0], (at, Decision::Share(share)) if share < 1.0 && at < 5.0));
        // It never costs a level, and larger pictures are tried ever less.
        assert!(decisions
            .iter()
            .all(|(_, decision)| matches!(decision, Decision::Share(_))));
        assert!(decisions.len() < 16, "{decisions:?}");
        let last_minutes = decisions.iter().filter(|(at, _)| *at > 300.0).count();
        assert!(last_minutes <= 4, "{decisions:?}");
    }

    #[test]
    fn it_gets_sharp_again_when_there_is_room() {
        let mut watched = Watched::default();
        let mut share = 1.0;
        let mut see = |seconds: f32, delta: f32| {
            for _ in 0..(seconds / delta) as u32 {
                if let Some(Decision::Share(next)) = watched.see(delta, share, Some(1.0)) {
                    share = next;
                }
            }
            share
        };
        assert!(see(6.0, 0.03) < 0.8);
        assert_eq!(see(60.0, 0.012), 1.0);
    }

    #[test]
    fn a_slow_processor_gets_a_lower_level_and_a_sharp_picture() {
        let decisions = play(30.0, |_, lowered| if lowered < 2 { 0.03 } else { 0.015 });
        let lowered: Vec<_> = decisions
            .iter()
            .filter(|(_, decision)| matches!(decision, Decision::Lower(_)))
            .collect();
        assert_eq!(lowered.len(), 2);
        assert!(lowered
            .iter()
            .all(|(_, decision)| *decision == Decision::Lower(1.0)));
        // It found out only once that small pictures do not help.
        let smaller = decisions.len() - lowered.len();
        assert!(smaller <= 2, "{decisions:?}");
    }

    /// A weak computer that starts with 5 pictures a second.
    #[test]
    fn a_hopeless_start_ends_within_seconds() {
        let decisions = play(30.0, |share, lowered| {
            [0.2, 0.1, 0.04][lowered.min(2) as usize] * share * share
        });
        let lowered = decisions
            .iter()
            .filter(|(_, decision)| matches!(decision, Decision::Lower(_)));
        let times: Vec<f32> = lowered.map(|(at, _)| *at).collect();
        assert!(times.len() == 2 && times[1] < 10.0, "{decisions:?}");
    }

    #[test]
    fn a_phone_goes_up_until_it_is_too_much() {
        // The time for a whole picture on each level.
        let play = |times: [f32; 3]| {
            let mut watched = Watched {
                climbs: true,
                ..Default::default()
            };
            let (mut now, mut share, mut level, mut changes) = (0.0, PHONE_SHARE, 0, 0);
            while now < 600.0 {
                let delta = (times[level] * share * share).max(1.0 / 60.0);
                now += delta;
                match watched.see(delta, share, Some(1.0)) {
                    Some(Decision::Share(next)) => share = next,
                    Some(Decision::Lower(next)) => (share, level) = (next, level - 1),
                    Some(Decision::Higher) if level < 2 => level += 1,
                    Some(Decision::Higher) => watched.climbs = false,
                    None => continue,
                }
                changes += 1;
            }
            (level, share, changes)
        };
        assert_eq!(play([0.005, 0.01, 0.015]).0, 2);
        let (level, share, changes) = play([0.01, 0.015, 0.04]);
        assert_eq!((level, share), (1, 1.0));
        assert!(changes < 10, "{changes}");
        // A slow one stays low and gets a smaller picture.
        let (level, share, _) = play([0.03, 0.06, 0.09]);
        assert!(level == 0 && share < 0.85, "{level} {share}");
    }

    #[test]
    fn single_slow_pictures_change_nothing() {
        let mut watched = Watched::default();
        for picture in 0..3000 {
            let delta = if picture % 60 == 0 { 0.25 } else { 0.014 };
            assert_eq!(watched.see(delta, 1.0, Some(1.0)), None);
        }
    }

    #[test]
    fn a_chosen_resolution_stays() {
        let mut watched = Watched::default();
        for _ in 0..1000 {
            let decision = watched.see(0.03, 1.0, None);
            assert!(matches!(decision, None | Some(Decision::Lower(1.0))));
        }
    }

    /// 2D games are sharp on phones.
    #[test]
    fn flat_games_start_with_the_full_picture_on_phones() {
        let mut app = crate::app::App::new();
        app.world.insert_resource(Quality {
            level: crate::render::QualityLevel::Low,
            auto_tune: true,
            starts_low: true,
            ..Default::default()
        });
        let mut tune = bevy_ecs::schedule::Schedule::default();
        tune.add_systems(tune_quality);
        let camera = app.world.spawn(Camera::orthographic(10.0)).id();
        tune.run(&mut app.world);
        assert_eq!(app.world.resource::<Quality>().resolution(), 1.0);
        // From a flat menu into a 3D level.
        let deep = Camera::perspective();
        app.world.entity_mut(camera).insert(deep);
        tune.run(&mut app.world);
        assert!(app.world.resource::<Quality>().resolution() < 0.6);
    }
}
