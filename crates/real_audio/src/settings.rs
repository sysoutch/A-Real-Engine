use bevy_ecs::prelude::Resource;
use serde::{Deserialize, Serialize};

/// Which volume setting a sound follows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Group {
    Music,
    #[default]
    Effects,
    Voice,
    Interface,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Music, Group::Effects, Group::Voice, Group::Interface];
}

/// Player-facing volumes, where 1 is unchanged and 0 is silent. Change them at
/// any time; save them together with the other game options.
#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AudioSettings {
    pub master: f32,
    pub music: f32,
    pub effects: f32,
    pub voice: f32,
    pub interface: f32,
    /// Silences everything without losing the volumes.
    pub muted: bool,
}

impl Default for AudioSettings {
    fn default() -> Self {
        Self {
            master: 1.0,
            music: 1.0,
            effects: 1.0,
            voice: 1.0,
            interface: 1.0,
            muted: false,
        }
    }
}

impl AudioSettings {
    pub fn volume(&self, group: Group) -> f32 {
        match group {
            Group::Music => self.music,
            Group::Effects => self.effects,
            Group::Voice => self.voice,
            Group::Interface => self.interface,
        }
    }

    pub fn set_volume(&mut self, group: Group, volume: f32) {
        *match group {
            Group::Music => &mut self.music,
            Group::Effects => &mut self.effects,
            Group::Voice => &mut self.voice,
            Group::Interface => &mut self.interface,
        } = volume;
    }

    pub(crate) fn master_volume(&self) -> f32 {
        if self.muted {
            0.0
        } else {
            self.master
        }
    }
}
