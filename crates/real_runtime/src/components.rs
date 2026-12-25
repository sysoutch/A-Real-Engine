//! Makes the components of all engine features available to scene files.

use real_audio::{AudioListener, AudioSource, Falloff, Group, Sound};
use real_engine::prelude::*;
use real_particles::{EmitterSettings, ParticleEmitter};
use real_paths::Pathway;
use real_physics::{
    CarPhysics, CharacterController, Collider, Dimension, ExternalForces, PlanePhysics, RigidBody,
    Velocity,
};
use real_plants::Plant;
use real_props::{Figure, Prop};
use real_scene::{find, name_of, Hint, Registry};
use real_vehicles::{Airplane, Car, Ship};
use serde::{Deserialize, Serialize};

use crate::footsteps::Footsteps;
use crate::{MeshCollider, TireMarks};

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct EmitterFile {
    image: Option<String>,
    settings: EmitterSettings,
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct AudioSourceFile {
    sound: String,
    group: Group,
    volume: f32,
    pitch: f32,
    pan: f32,
    looping: bool,
    paused: bool,
    falloff: Option<Falloff>,
    despawn_when_finished: bool,
}

impl Default for AudioSourceFile {
    fn default() -> Self {
        Self {
            sound: "coin".into(),
            group: Group::Effects,
            volume: 1.0,
            pitch: 1.0,
            pan: 0.0,
            looping: false,
            paused: false,
            falloff: Some(Falloff::default()),
            despawn_when_finished: false,
        }
    }
}

// `Joint` is left out: it names other entities, which scene files cannot yet.
pub(crate) fn register(registry: &mut Registry) {
    registry
        .register::<RigidBody>("RigidBody")
        .register::<Collider>("Collider")
        .register::<MeshCollider>("MeshCollider")
        .register::<Plant>("Plant")
        .register::<Pathway>("Pathway")
        .register::<Footsteps>("Footsteps")
        .register::<TireMarks>("TireMarks")
        .register::<CarPhysics>("CarPhysics")
        .register::<PlanePhysics>("PlanePhysics")
        .register::<Car>("Car")
        .register::<Airplane>("Airplane")
        .register::<Ship>("Ship")
        .register::<Prop>("Prop")
        .register::<Figure>("Figure")
        .register::<Dimension>("Dimension")
        .register::<Velocity>("Velocity")
        .register::<ExternalForces>("ExternalForces")
        .register::<CharacterController>("CharacterController")
        .register::<AudioListener>("AudioListener")
        .register_as::<ParticleEmitter, EmitterFile>(
            "ParticleEmitter",
            |world, emitter| {
                Ok(EmitterFile {
                    image: emitter
                        .image
                        .map(|image| name_of(world, image, "image"))
                        .transpose()?,
                    settings: emitter.settings.clone(),
                })
            },
            |world, file| {
                let mut emitter = ParticleEmitter::new(file.settings);
                emitter.image = file
                    .image
                    .map(|name| find::<Image>(world, &name, "image"))
                    .transpose()?;
                Ok(emitter)
            },
        )
        .register_as::<AudioSource, AudioSourceFile>(
            "AudioSource",
            |world, source| {
                Ok(AudioSourceFile {
                    sound: name_of(world, source.sound, "sound")?,
                    group: source.group,
                    volume: source.volume,
                    pitch: source.pitch,
                    pan: source.pan,
                    looping: source.looping,
                    paused: source.paused,
                    falloff: source.falloff,
                    despawn_when_finished: source.despawn_when_finished,
                })
            },
            |world, file| {
                let mut source = AudioSource::new(find::<Sound>(world, &file.sound, "sound")?);
                source.group = file.group;
                source.volume = file.volume;
                source.pitch = file.pitch;
                source.pan = file.pan;
                source.looping = file.looping;
                source.paused = file.paused;
                source.falloff = file.falloff;
                source.despawn_when_finished = file.despawn_when_finished;
                Ok(source)
            },
        )
        .hint("CharacterController.max_slope", Hint::Angle)
        .hint("Collider.friction", Hint::Range(0.0, 2.0))
        .hint("Collider.restitution", Hint::Range(0.0, 1.0))
        .hint("MeshCollider.friction", Hint::Range(0.0, 2.0))
        .hint("MeshCollider.restitution", Hint::Range(0.0, 1.0))
        .hint("Car.length", Hint::Range(1.0, 9.0))
        .hint("Car.width", Hint::Range(0.8, 3.0))
        .hint("Car.height", Hint::Range(0.6, 3.5))
        .hint("Car.wheels", Hint::Range(0.7, 1.4))
        .hint("Car.color", Hint::Color)
        .hint("Car.accent", Hint::Color)
        .hint("Ship.length", Hint::Range(5.0, 50.0))
        .hint("Ship.width", Hint::Range(1.5, 15.0))
        .hint("Ship.masts", Hint::Range(1.0, 3.0))
        .hint("Ship.cannons", Hint::Range(0.0, 12.0))
        .hint("Ship.wood_color", Hint::Color)
        .hint("Ship.accent", Hint::Color)
        .hint("Ship.sail_color", Hint::Color)
        .hint("Ship.sails", Hint::Range(0.0, 1.0))
        .hint("Ship.rocking", Hint::Range(0.0, 3.0))
        .hint("Prop.color", Hint::Color)
        .hint("Prop.accent", Hint::Color)
        .hint("Prop.parts", Hint::Range(0.0, 40.0))
        .hint("Prop.bands", Hint::Range(0.0, 20.0))
        .hint("Prop.wear", Hint::Range(0.0, 1.0))
        .hint("Prop.moss", Hint::Range(0.0, 1.0))
        .hint("Prop.broken", Hint::Range(0.0, 1.0))
        .hint("Prop.thick", Hint::Range(0.02, 1.0))
        .hint("Prop.hang", Hint::Range(0.0, 1.0))
        .hint("Prop.tufts", Hint::Range(0.0, 1.0))
        .hint("Prop.open", Hint::Range(0.0, 1.0))
        .hint("Figure.height", Hint::Range(0.2, 6.0))
        .hint("Figure.width", Hint::Range(0.75, 1.6))
        .hint("Figure.head", Hint::Range(0.6, 1.5))
        .hint("Figure.color", Hint::Color)
        .hint("Figure.accent", Hint::Color)
        .hint("Figure.hair_color", Hint::Color)
        .hint("Figure.hat_color", Hint::Color)
        .hint("Figure.shirt", Hint::Color)
        .hint("Figure.trousers", Hint::Color)
        .hint("Figure.shoes", Hint::Color)
        .hint("CarPhysics.top_speed", Hint::Range(1.0, 80.0))
        .hint("CarPhysics.reverse_speed", Hint::Range(0.0, 30.0))
        .hint("CarPhysics.acceleration", Hint::Range(1.0, 30.0))
        .hint("CarPhysics.braking", Hint::Range(1.0, 40.0))
        .hint("CarPhysics.steering", Hint::Angle)
        .hint("CarPhysics.grip", Hint::Range(0.2, 4.0))
        .hint("CarPhysics.slide", Hint::Range(0.1, 1.0))
        .hint("CarPhysics.drift", Hint::Range(0.05, 1.0))
        .hint("CarPhysics.help", Hint::Range(0.0, 1.0))
        .hint("CarPhysics.downforce", Hint::Range(0.0, 20.0))
        .hint("CarPhysics.travel", Hint::Range(0.02, 0.6))
        .hint("CarPhysics.stiffness", Hint::Range(0.5, 5.0))
        .hint("CarPhysics.damping", Hint::Range(0.1, 2.0))
        .hint("CarPhysics.lean", Hint::Range(0.0, 1.0))
        .hint("PlanePhysics.top_speed", Hint::Range(5.0, 300.0))
        .hint("PlanePhysics.stall_speed", Hint::Range(2.0, 80.0))
        .hint("PlanePhysics.acceleration", Hint::Range(1.0, 60.0))
        .hint("PlanePhysics.stall_angle", Hint::Angle)
        .hint("PlanePhysics.pitch", Hint::Range(0.2, 5.0))
        .hint("PlanePhysics.roll", Hint::Range(0.2, 8.0))
        .hint("PlanePhysics.yaw", Hint::Angle)
        .hint("PlanePhysics.load", Hint::Range(1.5, 12.0))
        .hint("PlanePhysics.flaps", Hint::Range(0.0, 1.5))
        .hint("PlanePhysics.help", Hint::Range(0.0, 1.0))
        .hint("PlanePhysics.limit", Hint::Angle)
        .hint("PlanePhysics.braking", Hint::Range(0.0, 30.0))
        .hint("PlanePhysics.travel", Hint::Range(0.02, 0.6))
        .hint("Airplane.length", Hint::Range(2.0, 30.0))
        .hint("Airplane.span", Hint::Range(2.0, 40.0))
        .hint("Airplane.color", Hint::Color)
        .hint("Airplane.accent", Hint::Color)
        .hint("TireMarks.dust", Hint::Range(0.0, 2.0))
        .hint("TireMarks.width", Hint::Range(0.05, 1.0))
        .hint("TireMarks.lasts", Hint::Range(1.0, 120.0))
        .hint("Footsteps.dust", Hint::Range(0.0, 2.0))
        .hint("Footsteps.size", Hint::Range(0.05, 1.0))
        .hint("Footsteps.stride", Hint::Range(0.1, 3.0))
        .hint("Footsteps.lasts", Hint::Range(1.0, 120.0))
        .hint("Pathway.width", Hint::Range(0.4, 16.0))
        .hint("Pathway.uneven", Hint::Range(0.0, 3.0))
        .hint("Pathway.color", Hint::Color)
        .hint("Plant.height", Hint::Range(0.3, 12.0))
        .hint("Plant.width", Hint::Range(0.3, 10.0))
        .hint("Plant.trunk", Hint::Range(0.02, 1.0))
        .hint("Plant.bare", Hint::Range(0.0, 0.8))
        .hint("Plant.lean", Hint::Range(-0.4, 0.4))
        .hint("Plant.fullness", Hint::Range(0.3, 1.6))
        .hint("Plant.leaf_color", Hint::Color)
        .hint("Plant.wood_color", Hint::Color)
        .hint("Plant.snow", Hint::Range(0.0, 1.0))
        .hint("Plant.blossoms", Hint::Range(0.0, 1.0))
        .hint("Plant.blossom_color", Hint::Color)
        .hint("Plant.wind", Hint::Range(0.0, 4.0))
        .hint("AudioListener.pan_strength", Hint::Range(0.0, 1.0))
        .hint("AudioSource.sound", Hint::Sound)
        .hint("AudioSource.volume", Hint::Range(0.0, 2.0))
        .hint("AudioSource.pan", Hint::Range(-1.0, 1.0))
        .hint("ParticleEmitter.image", Hint::Image)
        .hint("ParticleEmitter.settings.color.*.1", Hint::Color)
        .hint("ParticleEmitter.settings.shape.angle", Hint::Angle)
        .hint("ParticleEmitter.settings.rotation.min", Hint::Angle)
        .hint("ParticleEmitter.settings.rotation.max", Hint::Angle)
        .hint("ParticleEmitter.settings.spin.min", Hint::Angle)
        .hint("ParticleEmitter.settings.spin.max", Hint::Angle);
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_scene::Value;

    /// The editor can add every component, show it, and write it back unchanged.
    #[test]
    fn every_component_has_a_usable_default() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(crate::plugin);
        let registry = app.world.resource::<Registry>().clone();
        for name in registry.names() {
            let text = registry.close(name, &Value::Default).expect(name);
            let (value, _) = registry.open(name, &text).expect(name);
            assert_eq!(registry.close(name, &value).expect(name), text);
            let entity = app.world.spawn_empty().id();
            registry
                .insert(&mut app.world, entity, name, &text)
                .expect(name);
        }
        app.tick(1.0 / 60.0);
    }
}
