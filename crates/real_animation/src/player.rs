//! Animations of models.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::blend::{soft, Body, Layer, Nodes, Rest};
use crate::states::Values;
use crate::{AnimationStates, FinishedAnimations, State};

/// Plays the animations of the model below this entity. With
/// [`AnimationStates`], those decide what is played.
#[derive(Component, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[require(Transform, Playback)]
#[serde(default)]
pub struct AnimationPlayer {
    /// The name of an animation of `model`, of a model file with only one
    /// animation, or both as "models/fox.glb#Run". Empty for none.
    pub clip: String,
    /// The file whose animations can be named without it.
    pub model: String,
    pub speed: f32,
    pub looping: bool,
    /// Seconds to change from one animation to the next.
    pub fade: f32,
    pub paused: bool,
}

impl Default for AnimationPlayer {
    fn default() -> Self {
        Self {
            clip: String::new(),
            model: String::new(),
            speed: 1.0,
            looping: true,
            fade: 0.2,
            paused: false,
        }
    }
}

/// An animation on top of the others, such as waving while walking.
#[derive(Debug, Clone, PartialEq)]
pub struct Over {
    pub clip: String,
    /// Only moves this part and those that belong to it.
    pub part: Option<String>,
    pub speed: f32,
    pub looping: bool,
    /// Seconds to appear and to disappear.
    pub fade: f32,
}

impl Over {
    pub fn new(clip: impl Into<String>) -> Self {
        Self {
            clip: clip.into(),
            part: None,
            speed: 1.0,
            looping: false,
            fade: 0.15,
        }
    }
}

struct Top {
    layer: Layer,
    part: Option<String>,
    /// How visible it is while it disappears, from 1 to 0.
    leaving: Option<f32>,
}

/// What an [`AnimationPlayer`] is doing.
#[derive(Component, Default)]
pub struct Playback {
    /// The clip or state that was chosen last.
    chosen: Option<String>,
    restart: bool,
    moment: Option<f32>,
    forced: Option<String>,
    values: Values,
    /// The last one is the current one. Those before it are fading away.
    layers: Vec<Layer>,
    wanted: Vec<Over>,
    tops: Vec<Top>,
    body: Body,
}

impl Playback {
    /// The animation or state that is shown.
    pub fn current(&self) -> Option<&str> {
        let name = self.layers.last().map(|layer| layer.name.as_str());
        name.filter(|name| !name.is_empty())
    }

    /// An animation that does not repeat has reached its end.
    pub fn is_finished(&self) -> bool {
        self.layers.last().is_some_and(|layer| layer.finished)
    }

    /// Begins again, even if the same animation is playing already.
    pub fn restart(&mut self) {
        self.restart = true;
        self.moment = None;
    }

    /// Goes to a moment of the current animation, in seconds from its start,
    /// without fading. It plays on from there unless the player is paused.
    pub fn show_moment(&mut self, seconds: f32) {
        self.moment = Some(seconds);
    }

    /// Goes to a state without waiting for the rules.
    pub fn go_to(&mut self, state: impl Into<String>) {
        self.forced = Some(state.into());
    }

    /// Sets a value that the rules of [`AnimationStates`] ask about.
    pub fn set(&mut self, name: &str, value: f32) {
        match self.values.numbers.get_mut(name) {
            Some(known) => *known = value,
            None => {
                self.values.numbers.insert(name.into(), value);
            }
        }
    }

    /// Makes [`Test::Triggered`](crate::Test) true for one frame.
    pub fn trigger(&mut self, name: impl Into<String>) {
        self.values.triggers.insert(name.into());
    }

    pub fn play_over(&mut self, over: Over) {
        self.wanted.push(over);
    }

    /// Ends what was started with [`Self::play_over`].
    pub fn stop_over(&mut self) {
        self.wanted.clear();
        for top in &mut self.tops {
            top.leaving.get_or_insert(1.0);
        }
    }
}

/// Finds an animation by the names that [`AnimationPlayer::clip`] allows.
pub fn find_clip(
    clips: &Assets<AnimationClip>,
    model: &str,
    name: &str,
) -> Option<Handle<AnimationClip>> {
    if name.is_empty() {
        return None;
    }
    let exact = clips.find(name);
    exact
        .or_else(|| clips.find(&format!("{model}#{name}")))
        .or_else(|| {
            let names = clips.names();
            let label = |name: &str| {
                let file = name.rsplit('/').next().unwrap_or(name);
                file.split('.').next().map(String::from)
            };
            let mut parts = names.iter().filter_map(|full| full.split_once('#'));
            let wanted = label(name);
            let of_file = parts.find(|(file, _)| *file == name || label(file) == wanted);
            // Different models can have the same animations, so this comes last.
            let any = names
                .iter()
                .find(|full| full.split_once('#').is_some_and(|(_, part)| part == name));
            match (any, of_file) {
                (Some(full), _) => clips.find(full),
                (None, Some((file, part))) => clips.find(&format!("{file}#{part}")),
                (None, None) => None,
            }
        })
}

fn report_missing(name: &str) {
    if !name.is_empty() {
        log::warn!("there is no animation named `{name}`");
    }
}

fn state_layer(
    state: &State,
    fade: f32,
    model: &str,
    values: &Values,
    clips: &Assets<AnimationClip>,
) -> Layer {
    let find = |name: &str| {
        let found = find_clip(clips, model, name);
        if found.is_none() {
            report_missing(name);
        }
        found
    };
    let mut layer = Layer {
        name: state.name.clone(),
        speed: state.speed,
        looping: state.looping,
        fade,
        ..Default::default()
    };
    if state.clips.is_empty() {
        layer
            .clips
            .extend(find(&state.name).map(|clip| (clip, 1.0)));
    } else {
        let weights = state.weights(values);
        for (clip, weight) in state.clips.iter().zip(weights) {
            layer
                .clips
                .extend(find(&clip.clip).map(|clip| (clip, weight)));
        }
    }
    layer
}

fn choose(
    player: &AnimationPlayer,
    states: Option<&AnimationStates>,
    playback: &mut Playback,
    clips: &Assets<AnimationClip>,
) {
    let restart = std::mem::take(&mut playback.restart);
    let first = playback.layers.is_empty();
    let Some(states) = states.filter(|states| !states.states.is_empty()) else {
        if playback.chosen.as_ref() != Some(&player.clip) || restart {
            let clip = find_clip(clips, &player.model, &player.clip);
            if clip.is_none() {
                report_missing(&player.clip);
            }
            // Without a clip, everything goes back to where it was.
            playback.layers.push(Layer {
                name: clip.map(|_| player.clip.clone()).unwrap_or_default(),
                clips: clip.map(|clip| (clip, 1.0)).into_iter().collect(),
                fade: if first { 0.0 } else { player.fade },
                ..Default::default()
            });
            playback.chosen = Some(player.clip.clone());
        }
        if let Some(layer) = playback.layers.last_mut() {
            (layer.speed, layer.looping) = (player.speed, player.looping);
        }
        return;
    };

    let current = playback.chosen.as_deref();
    let current = current.and_then(|name| states.find(name));
    let left = playback
        .layers
        .last()
        .map_or(0.0, |layer| layer.left(clips));
    let forced = playback.forced.take();
    let forced = forced.and_then(|name| Some((states.find(&name)?, player.fade)));
    let next = match (forced, current) {
        (Some(forced), _) => Some(forced),
        (None, Some(state)) => states.next(&state.name, left, &playback.values),
        (None, None) => states.states.first().map(|state| (state, 0.0)),
    };
    playback.values.triggers.clear();
    if let Some((state, fade)) = next {
        let fade = if first { 0.0 } else { fade };
        let layer = state_layer(state, fade, &player.model, &playback.values, clips);
        playback.layers.push(layer);
        playback.chosen = Some(state.name.clone());
    } else if let (Some(state), Some(layer)) = (current, playback.layers.last_mut()) {
        // It may have been changed in the editor, or by a new value.
        *layer = Layer {
            played: layer.played,
            age: layer.age,
            finished: layer.finished,
            ..state_layer(state, layer.fade, &player.model, &playback.values, clips)
        };
    }
}

pub(crate) fn advance(
    In(delta): In<f32>,
    mut commands: Commands,
    clips: Res<Assets<AnimationClip>>,
    mut finished: ResMut<FinishedAnimations>,
    mut players: Query<(
        Entity,
        &AnimationPlayer,
        &mut Playback,
        Option<&AnimationStates>,
    )>,
    children: Query<&Children>,
    mut nodes: Nodes,
) {
    for (entity, player, mut playback, states) in &mut players {
        let playback = &mut *playback;
        choose(player, states, playback, &clips);
        if let Some(seconds) = playback.moment.take() {
            playback
                .layers
                .drain(..playback.layers.len().saturating_sub(1));
            if let Some(layer) = playback.layers.last_mut() {
                layer.age = layer.fade;
                layer.played = seconds / layer.duration(&clips).max(1e-6);
                layer.finished = false;
            }
        }
        playback.body.find(entity, &children, &nodes, &mut commands);
        for over in std::mem::take(&mut playback.wanted) {
            let clip = find_clip(&clips, &player.model, &over.clip);
            let Some(clip) = clip else {
                report_missing(&over.clip);
                continue;
            };
            if let Some(part) = over.part.as_ref().filter(|part| !playback.body.has(part)) {
                log::warn!("the model has no part named `{part}`");
                continue;
            }
            playback.tops.push(Top {
                layer: Layer {
                    name: over.clip,
                    clips: vec![(clip, 1.0)],
                    speed: over.speed,
                    looping: over.looping,
                    fade: over.fade,
                    ..Default::default()
                },
                part: over.part,
                leaving: None,
            });
        }

        let delta = if player.paused { 0.0 } else { delta };
        let last = playback.layers.len().saturating_sub(1);
        for (index, layer) in playback.layers.iter_mut().enumerate() {
            if layer.advance(delta, &clips) && index == last {
                finished.0.push((entity, layer.name.clone()));
            }
        }
        // What is fully covered is not needed any more.
        let covering = playback.layers.iter().rposition(|l| l.weight() >= 1.0);
        playback.layers.drain(..covering.unwrap_or(0));
        for top in &mut playback.tops {
            if top.layer.advance(delta, &clips) {
                finished.0.push((entity, top.layer.name.clone()));
            }
            let ending = !top.layer.looping && top.layer.left(&clips) <= top.layer.fade;
            if ending || top.leaving.is_some() {
                let step = delta / top.layer.fade.max(1e-6);
                top.leaving = Some(top.leaving.unwrap_or(1.0) - step);
            }
        }
        playback
            .tops
            .retain(|top| top.leaving.is_none_or(|left| left > 0.0));

        let mut pose = playback.body.rest();
        for (index, layer) in playback.layers.iter().enumerate() {
            let weight = if index == 0 { 1.0 } else { layer.weight() };
            playback
                .body
                .add(&mut pose, layer, weight, false, None, &clips);
        }
        for top in &playback.tops {
            let weight = top.layer.weight() * top.leaving.map_or(1.0, soft);
            let from = top.part.as_deref();
            playback
                .body
                .add(&mut pose, &top.layer, weight, true, from, &clips);
        }
        playback.body.show(&pose, &mut nodes);
    }
}

/// Puts everything back to where it was before animations moved it.
pub(crate) fn reset(
    mut commands: Commands,
    mut players: Query<&mut Playback>,
    mut parts: Query<(Entity, &Rest, &mut Transform)>,
) {
    for mut playback in &mut players {
        for entity in playback.body.moved() {
            if let Ok((_, rest, mut place)) = parts.get_mut(entity) {
                *place = rest.0;
            }
        }
        *playback = Playback::default();
    }
    for (entity, ..) in &parts {
        commands.entity(entity).remove::<Rest>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Condition, StateClip, Test, Transition};
    use real_engine::animation::{Interpolation, Keys, Track};

    fn slide(node: &str, to: Vec3, seconds: f32) -> AnimationClip {
        let values = vec![Vec4::ZERO, to.extend(0.0)];
        AnimationClip::new(vec![Track {
            node: node.into(),
            // Starts late, as files from Blender do.
            translation: Keys::new(vec![1.0, 1.0 + seconds], values, Interpolation::Linear),
            ..Default::default()
        }])
    }

    /// A model with an arm on its chest.
    fn model(player: AnimationPlayer) -> (App, Entity, [Entity; 2]) {
        let mut app = App::new();
        app.add_plugin(crate::plugin);
        let mut clips = app.world.resource_mut::<Assets<AnimationClip>>();
        clips.add_named("m.glb#Walk", slide("Chest", Vec3::X, 1.0));
        clips.add_named("m.glb#Run", slide("Chest", Vec3::X * 3.0, 0.5));
        clips.add_named("m.glb#Wave", slide("Arm", Vec3::Y, 1.0));
        let root = app.world.spawn(player).id();
        let part = |app: &mut App, name: &'static str, parent| {
            let place = Transform::from_xyz(0.0, 0.0, 5.0);
            app.world
                .spawn((Name::new(name), place, ChildOf(parent)))
                .id()
        };
        let chest = part(&mut app, "Chest", root);
        let arm = part(&mut app, "Arm", chest);
        (app, root, [chest, arm])
    }

    fn place(app: &App, entity: Entity) -> Vec3 {
        app.world.get::<Transform>(entity).unwrap().translation
    }

    #[test]
    fn animations_blend_and_lie_over_each_other() {
        let player = AnimationPlayer {
            clip: "Walk".into(),
            model: "m.glb".into(),
            looping: false,
            ..Default::default()
        };
        let (mut app, root, [chest, arm]) = model(player);
        app.tick(0.25);
        app.tick(0.25);
        assert!(place(&app, chest).abs_diff_eq(Vec3::X * 0.5, 1e-4));
        // Untouched parts stay where they are.
        assert_eq!(place(&app, arm), Vec3::Z * 5.0);

        let mut playback = app.world.get_mut::<Playback>(root).unwrap();
        playback.play_over(Over {
            part: Some("Arm".into()),
            fade: 0.0,
            ..Over::new("Wave")
        });
        app.tick(0.25);
        app.tick(0.25);
        assert!(place(&app, arm).abs_diff_eq(Vec3::Y * 0.5, 1e-4));
        let finished = &app.world.resource::<FinishedAnimations>().0;
        assert_eq!(*finished, [(root, "Walk".to_string())]);
        for _ in 0..3 {
            app.tick(0.25);
        }
        // Waving is over, so the arm is back.
        assert_eq!(place(&app, arm), Vec3::Z * 5.0);

        // Without a part, it moves all it knows.
        let mut playback = app.world.get_mut::<Playback>(root).unwrap();
        playback.play_over(Over {
            fade: 0.0,
            ..Over::new("Wave")
        });
        app.tick(0.25);
        app.tick(0.25);
        assert!(place(&app, arm).abs_diff_eq(Vec3::Y * 0.5, 1e-4));
        assert!(place(&app, chest).abs_diff_eq(Vec3::X, 1e-4));
        for _ in 0..3 {
            app.tick(0.25);
        }

        app.world.get_mut::<AnimationPlayer>(root).unwrap().clip = String::new();
        app.tick(0.1);
        let half = place(&app, chest);
        assert!(half.abs_diff_eq(Vec3::new(0.5, 0.0, 2.5), 1e-3), "{half}");
        crate::reset(&mut app.world);
        assert_eq!(place(&app, chest), Vec3::Z * 5.0);
    }

    #[test]
    fn rules_switch_and_mix_animations() {
        let (mut app, root, [chest, _]) = model(AnimationPlayer::default());
        let clip = |clip: &str, at| StateClip {
            clip: clip.into(),
            at,
        };
        let way = |from: &str, to: &str, is, at_end| Transition {
            from: from.into(),
            to: to.into(),
            when: Vec::from_iter(is)
                .into_iter()
                .map(|is| Condition {
                    is,
                    ..Default::default()
                })
                .collect(),
            at_end,
            fade: 0.0,
        };
        let state = |name: &str, clips, looping| State {
            name: name.into(),
            clips,
            looping,
            ..Default::default()
        };
        app.world.entity_mut(root).insert(AnimationStates {
            states: vec![
                state("Idle", vec![clip("Wave", 0.0)], true),
                state("Move", vec![clip("Run", 4.0), clip("Walk", 2.0)], true),
                state("Wave", vec![], false),
            ],
            transitions: vec![
                way("Idle", "Move", Some(Test::Above(0.1)), false),
                way("Move", "Wave", Some(Test::Triggered), false),
                way("Wave", "Idle", None, true),
            ],
        });
        let current = |app: &App| {
            let playback = app.world.get::<Playback>(root).unwrap();
            playback.current().unwrap().to_string()
        };
        app.tick(0.1);
        assert_eq!(current(&app), "Idle");
        // Between walking and running: 0.75 seconds long and 2 meters wide.
        app.world
            .get_mut::<Playback>(root)
            .unwrap()
            .set("speed", 3.0);
        app.tick(0.25);
        assert_eq!(current(&app), "Move");
        let x = place(&app, chest).x;
        assert!((x - 2.0 / 3.0).abs() < 1e-3, "{x}");

        app.world
            .get_mut::<Playback>(root)
            .unwrap()
            .trigger("speed");
        app.tick(0.25);
        assert_eq!(current(&app), "Wave");
        app.world
            .get_mut::<Playback>(root)
            .unwrap()
            .set("speed", 0.0);
        for _ in 0..4 {
            app.tick(0.25);
        }
        assert_eq!(current(&app), "Idle");
    }
}
