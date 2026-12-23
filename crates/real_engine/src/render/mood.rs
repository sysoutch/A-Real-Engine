//! A mood that is laid over a game from outside, by the page around it or a
//! menu for the player, without the game knowing about it.

use bevy_ecs::prelude::*;
use glam::{Quat, Vec4};

use super::scene::{DirectionalLight, Environment, Look, LookPreset};
use super::sky::{SkyPreset, Skybox};
use crate::transform::Transform;

/// What the game had before its sky was changed.
#[derive(Debug, Clone)]
struct OwnSky {
    sky: Vec4,
    horizon: Vec4,
    ambient: f32,
    skybox: Skybox,
    sun: Option<(DirectionalLight, Quat)>,
}

/// Lays a look and a sky over what the game has. `None` gives the game its own
/// back. A game that loads another scene keeps the mood.
#[derive(Debug, Default)]
pub struct Mood {
    look: Option<(LookPreset, Look)>,
    sky: Option<(SkyPreset, OwnSky)>,
}

impl Mood {
    /// Call it before every picture. It only does something when something
    /// changed.
    pub fn follow(&mut self, world: &mut World, look: Option<LookPreset>, sky: Option<SkyPreset>) {
        self.follow_look(world, look);
        self.follow_sky(world, sky);
    }

    fn follow_look(&mut self, world: &mut World, wanted: Option<LookPreset>) {
        if wanted.is_none() && self.look.is_none() {
            return;
        }
        let shown = world.resource::<Environment>().look;
        // What the game has now, unless it is what was laid over it.
        let own = match self.look {
            Some((laid, own)) if shown == Look::preset(laid) => own,
            _ => shown,
        };
        let next = wanted.map_or(own, Look::preset);
        self.look = wanted.map(|look| (look, own));
        if shown != next {
            world.resource_mut::<Environment>().look = next;
        }
    }

    fn follow_sky(&mut self, world: &mut World, wanted: Option<SkyPreset>) {
        if wanted.is_none() && self.sky.is_none() {
            return;
        }
        let environment = world.resource::<Environment>();
        let laid = self.sky.take();
        let laid = laid.filter(|(sky, _)| sky.is_in(environment));
        if let (Some(wanted), Some((sky, own))) = (wanted, &laid) {
            if wanted == *sky {
                self.sky = Some((wanted, own.clone()));
                return;
            }
        }
        let laid_over = laid.is_some();
        let own = match laid {
            Some((_, own)) => own,
            None => OwnSky {
                sky: environment.sky,
                horizon: environment.horizon,
                ambient: environment.ambient,
                skybox: environment.skybox.clone(),
                sun: first_sun(world).map(|(light, transform)| (*light, transform.rotation)),
            },
        };
        if let Some(wanted) = wanted {
            // From its own sun, so that it stays on the same side.
            wanted.apply(world);
            self.sky = Some((wanted, own));
        } else if laid_over {
            let mut environment = world.resource_mut::<Environment>();
            environment.sky = own.sky;
            environment.horizon = own.horizon;
            environment.ambient = own.ambient;
            environment.skybox = own.skybox;
            if let Some((light, rotation)) = own.sun {
                if let Some((mut now, mut transform)) = first_sun(world) {
                    *now = light;
                    transform.rotation = rotation;
                }
            }
        }
    }
}

fn first_sun(world: &mut World) -> Option<(Mut<'_, DirectionalLight>, Mut<'_, Transform>)> {
    let mut suns = world.query::<(&mut DirectionalLight, &mut Transform)>();
    suns.iter_mut(world).next()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_gets_its_own_mood_back() {
        let mut world = World::new();
        let own = Environment {
            look: Look::preset(LookPreset::Vivid),
            ambient: 0.31,
            ..Default::default()
        };
        world.insert_resource(own.clone());
        let turned = Transform {
            rotation: Quat::from_rotation_x(-1.0),
            ..Default::default()
        };
        let sun = world.spawn((DirectionalLight::default(), turned)).id();
        let mut mood = Mood::default();
        mood.follow(&mut world, None, None);
        assert_eq!(*world.resource::<Environment>(), own);
        for sky in [SkyPreset::Sunset, SkyPreset::Night] {
            for _ in 0..2 {
                mood.follow(&mut world, Some(LookPreset::Noir), Some(sky));
            }
            assert!(sky.is_in(world.resource::<Environment>()));
        }
        // The game starts over and brings its own again: the mood stays.
        world.insert_resource(own.clone());
        *world.get_mut::<Transform>(sun).unwrap() = turned;
        mood.follow(&mut world, Some(LookPreset::Noir), Some(SkyPreset::Night));
        let shown = world.resource::<Environment>();
        assert!(SkyPreset::Night.is_in(shown) && shown.look == Look::preset(LookPreset::Noir));
        mood.follow(&mut world, None, None);
        assert_eq!(*world.resource::<Environment>(), own);
        assert_eq!(*world.get::<Transform>(sun).unwrap(), turned);
    }
}
