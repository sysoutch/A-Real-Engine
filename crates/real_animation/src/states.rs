//! Rules that decide which animation a character shows.

use std::collections::{BTreeMap, BTreeSet};

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::AnimationPlayer;

/// Switches animations by rules, such as "run while the speed is above 0.1".
/// It starts with the first state.
#[derive(Component, Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[require(AnimationPlayer)]
#[serde(default)]
pub struct AnimationStates {
    pub states: Vec<State>,
    /// The first one that fits is used.
    pub transitions: Vec<Transition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct State {
    pub name: String,
    /// Empty for the clip with the same name as the state. Several are mixed by
    /// the value called `blend_by`.
    pub clips: Vec<StateClip>,
    pub blend_by: String,
    pub speed: f32,
    pub looping: bool,
}

impl Default for State {
    fn default() -> Self {
        Self {
            name: String::new(),
            clips: Vec::new(),
            blend_by: "speed".into(),
            speed: 1.0,
            looping: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct StateClip {
    pub clip: String,
    /// At this value only this clip is shown. Between two of them, both are.
    pub at: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Transition {
    /// Empty for any state.
    pub from: String,
    pub to: String,
    /// All of them must be true.
    pub when: Vec<Condition>,
    /// Wait until the animation is over.
    pub at_end: bool,
    /// Seconds to change from one to the other.
    pub fade: f32,
}

impl Default for Transition {
    fn default() -> Self {
        Self {
            from: String::new(),
            to: String::new(),
            when: Vec::new(),
            at_end: false,
            fade: 0.2,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Condition {
    pub value: String,
    pub is: Test,
}

impl Default for Condition {
    fn default() -> Self {
        Self {
            value: "speed".into(),
            is: Test::Above(0.1),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Test {
    Above(f32),
    Below(f32),
    /// Set off by a script in this frame.
    Triggered,
}

/// What rules can ask about.
#[derive(Debug, Default)]
pub(crate) struct Values {
    pub numbers: BTreeMap<String, f32>,
    pub triggers: BTreeSet<String>,
}

impl Values {
    pub fn number(&self, name: &str) -> f32 {
        self.numbers.get(name).copied().unwrap_or(0.0)
    }

    /// What nobody has set yet fits nothing. In the editor, for example, there
    /// are no physics that could tell whether a character is on the ground.
    fn fits(&self, condition: &Condition) -> bool {
        let known = self.numbers.get(&condition.value);
        match condition.is {
            Test::Above(limit) => known.is_some_and(|&value| value > limit),
            Test::Below(limit) => known.is_some_and(|&value| value < limit),
            Test::Triggered => self.triggers.contains(&condition.value),
        }
    }
}

impl AnimationStates {
    pub fn find(&self, name: &str) -> Option<&State> {
        self.states.iter().find(|state| state.name == name)
    }

    /// Where to go from `current`, and how fast. `left` is how many seconds of
    /// the animation remain.
    pub(crate) fn next(&self, current: &str, left: f32, values: &Values) -> Option<(&State, f32)> {
        self.transitions
            .iter()
            .filter(|way| way.from.is_empty() || way.from == current)
            // Fading out begins before the end, so that nothing stands still.
            .filter(|way| way.to != current && (!way.at_end || left <= way.fade))
            .filter(|way| way.when.iter().all(|condition| values.fits(condition)))
            .find_map(|way| Some((self.find(&way.to)?, way.fade)))
    }
}

impl State {
    /// How much of each clip is shown.
    pub(crate) fn weights(&self, values: &Values) -> Vec<f32> {
        let value = values.number(&self.blend_by);
        let place = |index: usize| self.clips[index].at;
        let mut order: Vec<usize> = (0..self.clips.len()).collect();
        order.sort_by(|&a, &b| place(a).total_cmp(&place(b)));
        let mut weights = vec![0.0; self.clips.len()];
        let after = order.partition_point(|&index| place(index) <= value);
        match (after.checked_sub(1).map(|i| order[i]), order.get(after)) {
            (Some(low), Some(&high)) => {
                let part = (value - place(low)) / (place(high) - place(low));
                (weights[low], weights[high]) = (1.0 - part, part);
            }
            (Some(only), None) | (None, Some(&only)) => weights[only] = 1.0,
            (None, None) => {}
        }
        weights
    }
}
