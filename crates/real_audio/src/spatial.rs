use bevy_ecs::prelude::*;
use real_engine::prelude::{Assets, Handle, Mat4, Transform, Vec3};
use serde::{Deserialize, Serialize};

use crate::{Group, Sound};

/// The ears of the scene, usually on the camera. With several listeners, as in
/// split screen, each sound is heard by the one it is loudest for.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
pub struct AudioListener {
    /// Ignore Z, so that a 2D camera's distance from the scene and the draw
    /// layers do not matter.
    pub ignore_z: bool,
    /// How far sounds move to one side, from 0 (always centered) to 1.
    pub pan_strength: f32,
}

impl AudioListener {
    pub fn two_d() -> Self {
        Self {
            ignore_z: true,
            pan_strength: 0.8,
        }
    }

    pub fn three_d() -> Self {
        Self {
            ignore_z: false,
            pan_strength: 0.8,
        }
    }
}

/// How volume drops with distance.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Falloff {
    /// Full volume up to this distance.
    pub near: f32,
    /// Silent from this distance on.
    pub far: f32,
    /// 1 fades evenly; higher values drop faster close to the source.
    pub curve: f32,
}

impl Default for Falloff {
    fn default() -> Self {
        Self::new(1.0, 30.0)
    }
}

impl Falloff {
    pub fn new(near: f32, far: f32) -> Self {
        Self {
            near,
            far,
            curve: 2.0,
        }
    }

    pub fn gain(&self, distance: f32) -> f32 {
        if distance <= self.near {
            1.0
        } else if distance < self.far {
            let progress = (distance - self.near) / (self.far - self.near);
            (1.0 - progress).powf(self.curve.max(0.0))
        } else {
            0.0
        }
    }
}

/// Plays a sound from an entity and follows it. All fields can change while it
/// plays; a new `sound` or `group` starts from the beginning. The sound stops
/// when the entity or this component is removed.
#[derive(Component, Debug, Clone)]
#[require(Transform)]
pub struct AudioSource {
    pub sound: Handle<Sound>,
    pub group: Group,
    pub volume: f32,
    /// Playback speed: 2 is one octave higher and twice as fast.
    pub pitch: f32,
    /// -1 is left, 1 is right. Added to the pan from the position.
    pub pan: f32,
    pub looping: bool,
    pub paused: bool,
    /// `None` plays at the same volume everywhere.
    pub falloff: Option<Falloff>,
    /// Despawn the entity once a sound that does not loop has ended.
    pub despawn_when_finished: bool,
    pub(crate) state: SourceState,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SourceState {
    Start,
    Playing,
    Finished,
}

impl AudioSource {
    /// Plays once.
    pub fn new(sound: Handle<Sound>) -> Self {
        Self {
            sound,
            group: Group::default(),
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            looping: false,
            paused: false,
            falloff: Some(Falloff::default()),
            despawn_when_finished: false,
            state: SourceState::Start,
        }
    }

    pub fn looping(sound: Handle<Sound>) -> Self {
        Self {
            looping: true,
            ..Self::new(sound)
        }
    }

    pub fn with_volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    pub fn with_group(mut self, group: Group) -> Self {
        self.group = group;
        self
    }

    pub fn with_falloff(mut self, falloff: impl Into<Option<Falloff>>) -> Self {
        self.falloff = falloff.into();
        self
    }

    /// Plays from the beginning again.
    pub fn restart(&mut self) {
        self.state = SourceState::Start;
    }

    /// True once a sound that does not loop has ended.
    pub fn finished(&self) -> bool {
        self.state == SourceState::Finished
    }
}

/// A listener's place in the world.
pub(crate) struct Ear {
    position: Vec3,
    right: Vec3,
    listener: AudioListener,
}

impl Ear {
    pub fn new(listener: AudioListener, world: Mat4) -> Self {
        let mut right = world.x_axis.truncate();
        if listener.ignore_z {
            right.z = 0.0;
        }
        Self {
            position: world.w_axis.truncate(),
            right: right.normalize_or_zero(),
            listener,
        }
    }

    /// Volume and pan of a sound at `position`.
    fn hear(&self, position: Vec3, falloff: &Falloff) -> (f32, f32) {
        let mut offset = position - self.position;
        if self.listener.ignore_z {
            offset.z = 0.0;
        }
        let distance = offset.length();
        // Softened within the near range, so a sound passing through the
        // listener does not jump from one side to the other.
        let near = falloff.near.max(0.01);
        let side = offset.dot(self.right) / (distance * distance + near * near).sqrt();
        (falloff.gain(distance), side * self.listener.pan_strength)
    }
}

/// Volume and pan for the listener that hears it loudest. Without any
/// listener, everything is heard at full volume.
pub(crate) fn hear(ears: &[Ear], position: Vec3, falloff: &Falloff) -> (f32, f32) {
    ears.iter()
        .map(|ear| ear.hear(position, falloff))
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .unwrap_or((1.0, 0.0))
}

pub(crate) type Nodes<'w, 's> = Query<'w, 's, (&'static Transform, Option<&'static ChildOf>)>;

/// The same matrix the engine writes to `GlobalTransform`. That system cannot
/// be named from here, so this one may run before it; reading the component
/// would then start new sounds at the origin.
pub(crate) fn world_matrix(entity: Entity, nodes: &Nodes) -> Mat4 {
    let mut matrix = Mat4::IDENTITY;
    let mut next = Some(entity);
    while let Some((transform, parent)) = next.and_then(|entity| nodes.get(entity).ok()) {
        matrix = transform.matrix() * matrix;
        next = parent.map(ChildOf::parent);
    }
    matrix
}

pub(crate) type Sounds = Assets<Sound>;
