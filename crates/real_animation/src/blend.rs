//! Turns running animations into places for the parts of a model.

use std::collections::{HashMap, VecDeque};

use real_engine::prelude::*;

use crate::AnimationPlayer;

/// Where a part was before anything moved it.
#[derive(Component, Clone, Copy)]
pub(crate) struct Rest(pub Transform);

pub(crate) type Nodes<'w, 's> = Query<
    'w,
    's,
    (
        &'static mut Transform,
        Option<&'static Name>,
        Option<&'static Rest>,
        Has<AnimationPlayer>,
    ),
>;

pub(crate) struct Part {
    entity: Entity,
    name: String,
    /// Position of the part it belongs to. Always a smaller number.
    parent: Option<usize>,
    rest: Transform,
    /// An animation moved it at least once.
    moved: bool,
}

/// One animation that is running, or several mixed by a value.
#[derive(Debug, Clone, Default)]
pub(crate) struct Layer {
    /// Of the animation or state.
    pub name: String,
    pub clips: Vec<(Handle<AnimationClip>, f32)>,
    /// How often it was played through. Clips of different lengths stay in step
    /// this way.
    pub played: f32,
    pub speed: f32,
    pub looping: bool,
    /// Seconds until it is fully visible, and how many have passed.
    pub fade: f32,
    pub age: f32,
    pub finished: bool,
}

/// Slow at both ends.
pub(crate) fn soft(part: f32) -> f32 {
    let part = part.clamp(0.0, 1.0);
    part * part * (3.0 - 2.0 * part)
}

impl Layer {
    pub fn duration(&self, clips: &Assets<AnimationClip>) -> f32 {
        let known = self.clips.iter().filter_map(|&(clip, weight)| {
            let clip = clips.get(clip)?;
            Some((clip.duration * weight, weight))
        });
        let (time, total) = known.fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
        if total > 0.0 {
            time / total
        } else {
            0.0
        }
    }

    pub fn weight(&self) -> f32 {
        if self.fade > 0.0 {
            soft(self.age / self.fade)
        } else {
            1.0
        }
    }

    /// Seconds until the end.
    pub fn left(&self, clips: &Assets<AnimationClip>) -> f32 {
        let part = match self.speed >= 0.0 {
            true => 1.0 - self.played,
            false => 1.0 + self.played,
        };
        part.max(0.0) * self.duration(clips) / self.speed.abs().max(1e-6)
    }

    /// Returns whether it has just reached its end.
    pub fn advance(&mut self, delta: f32, clips: &Assets<AnimationClip>) -> bool {
        self.age += delta;
        let duration = self.duration(clips);
        self.played += if duration > 0.0 {
            delta * self.speed / duration
        } else {
            // Nothing but a pose.
            1.0
        };
        let ended = !self.looping && !self.finished && self.played.abs() >= 1.0;
        self.finished |= ended;
        ended && !self.clips.is_empty()
    }

    /// The part of the way through, from 0 to 1.
    fn phase(&self) -> f32 {
        let backwards = self.speed < 0.0;
        match self.looping {
            true => self.played.rem_euclid(1.0),
            false if backwards => (1.0 + self.played).clamp(0.0, 1.0),
            false => self.played.clamp(0.0, 1.0),
        }
    }
}

/// The parts of one model.
#[derive(Default)]
pub(crate) struct Body {
    pub parts: Vec<Part>,
    names: HashMap<String, usize>,
    /// For each clip, which part each of its tracks moves.
    links: HashMap<Handle<AnimationClip>, (u64, Vec<Option<usize>>)>,
}

impl Body {
    /// Finds the parts below an entity, unless they are known and still there.
    pub fn find(
        &mut self,
        root: Entity,
        children: &Query<&Children>,
        nodes: &Nodes,
        commands: &mut Commands,
    ) {
        let known = self.parts.iter_mut().all(|part| {
            let Ok((_, _, rest, _)) = nodes.get(part.entity) else {
                return false;
            };
            part.rest = rest.map_or(part.rest, |rest| rest.0);
            true
        });
        if known && !self.parts.is_empty() {
            return;
        }
        *self = Self::default();
        let mut open = VecDeque::from([(root, None)]);
        while let Some((above, parent)) = open.pop_front() {
            for &entity in children.get(above).into_iter().flatten() {
                let Ok((transform, name, rest, animated)) = nodes.get(entity) else {
                    continue;
                };
                // Something else that is held, with its own animations.
                if animated {
                    continue;
                }
                let index = self.parts.len();
                let name = name.map_or("", |name| name.as_str());
                if !name.is_empty() {
                    self.names.entry(name.into()).or_insert(index);
                }
                if rest.is_none() {
                    commands.entity(entity).insert(Rest(*transform));
                }
                self.parts.push(Part {
                    entity,
                    name: name.into(),
                    parent,
                    rest: rest.map_or(*transform, |rest| rest.0),
                    moved: false,
                });
                open.push_back((entity, Some(index)));
            }
        }
    }

    pub fn has(&self, name: &str) -> bool {
        self.names.contains_key(name)
    }

    pub fn rest(&self) -> Vec<Transform> {
        self.parts.iter().map(|part| part.rest).collect()
    }

    /// Mixes a layer into `pose`. If it lies `over` others, only what it moves
    /// counts, and only from one part on if there is one.
    pub fn add(
        &mut self,
        pose: &mut [Transform],
        layer: &Layer,
        weight: f32,
        over: bool,
        from: Option<&str>,
        clips: &Assets<AnimationClip>,
    ) {
        let mut own = self.rest();
        let mut touched = vec![false; own.len()];
        let mut total = 0.0;
        for &(handle, share) in &layer.clips {
            let Some(clip) = clips.get(handle).filter(|_| share > 0.0) else {
                continue;
            };
            total += share;
            let version = clips.version(handle).unwrap_or_default();
            let known = self.links.get(&handle);
            if known.is_none_or(|(known, _)| *known != version) {
                let names = clip.tracks.iter().map(|track| track.node.as_str());
                let links = names.map(|name| self.names.get(name).copied()).collect();
                self.links.insert(handle, (version, links));
            }
            let time = layer.phase() * clip.duration;
            let mut moved = self.rest();
            for (track, &link) in clip.tracks.iter().zip(&self.links[&handle].1) {
                if let Some(index) = link {
                    track.apply(time, &mut moved[index]);
                    touched[index] = true;
                }
            }
            for (own, moved) in own.iter_mut().zip(&moved) {
                *own = own.lerp(moved, share / total);
            }
        }

        let mut inside = vec![from.is_none(); own.len()];
        for index in 0..own.len() {
            let part = &mut self.parts[index];
            if let Some(from) = from {
                let above = part.parent.is_some_and(|parent| inside[parent]);
                inside[index] = above || part.name == from;
            }
            if inside[index] && (!over || touched[index]) {
                part.moved |= touched[index];
                pose[index] = pose[index].lerp(&own[index], weight);
            }
        }
    }

    /// The parts that animations have moved.
    pub fn moved(&self) -> impl Iterator<Item = Entity> + '_ {
        let moved = self.parts.iter().filter(|part| part.moved);
        moved.map(|part| part.entity)
    }

    pub fn show(&self, pose: &[Transform], nodes: &mut Nodes) {
        for (part, place) in self.parts.iter().zip(pose) {
            // The rest is left to the game.
            if !part.moved {
                continue;
            }
            if let Ok((mut transform, ..)) = nodes.get_mut(part.entity) {
                transform.set_if_neq(*place);
            }
        }
    }
}
