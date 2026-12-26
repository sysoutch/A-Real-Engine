//! Objects that are out of the game: neither drawn, heard nor touched.

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use serde::{Deserialize, Serialize};

/// Takes an object out of the game, with everything inside of it, until a script
/// sets `active` or [`set_active`] is called. In a scene file it starts like that.
#[derive(Component, Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Off {}

/// The name of [`Off`] in scene files.
pub const OFF: &str = "Off";

/// Whether an object takes part itself. Something it is inside of may still be off.
pub fn is_active(world: &World, entity: Entity) -> bool {
    world.get::<Off>(entity).is_none()
}

/// Takes an object out of the game or brings it back.
pub fn set_active(world: &mut World, entity: Entity, active: bool) {
    match active {
        true => world.entity_mut(entity).remove::<Off>(),
        false => world.entity_mut(entity).insert(Off {}),
    };
    show_active(world, entity);
}

/// Whether an object is out of the game, by itself or because of something above it.
pub fn is_resting(world: &World, entity: Entity) -> bool {
    world.get::<Disabled>(entity).is_some()
}

/// Gives [`Disabled`] to what is out of the game, below `entity` too. No system
/// finds such objects. Call it after [`Off`] or the parent of an object changed.
pub fn show_active(world: &mut World, entity: Entity) {
    let parent = world.get::<ChildOf>(entity).map(ChildOf::parent);
    let above = parent.is_some_and(|parent| is_resting(world, parent));
    let mut open = vec![(entity, above)];
    while let Some((entity, above)) = open.pop() {
        let out = above || !is_active(world, entity);
        if out != is_resting(world, entity) {
            match out {
                true => world.entity_mut(entity).insert(Disabled),
                false => world.entity_mut(entity).remove::<Disabled>(),
            };
        }
        let children = world.get::<Children>(entity);
        open.extend(children.into_iter().flatten().map(|child| (*child, out)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{capture, copy, spawn, Scene};
    use real_engine::prelude::App;

    const SCENE: &str = r#"(version: 1, entities: [
        (name: Some("Group"), components: {"Transform": (), "Off": ()}),
        (name: Some("Inside"), parent: Some(0), components: {"Transform": ()}),
        (name: Some("Beside"), components: {"Transform": ()}),
    ])"#;

    fn found(world: &mut World, name: &str) -> bool {
        let mut names = world.query::<&Name>();
        names.iter(world).any(|other| other.as_str() == name)
    }

    #[test]
    fn a_scene_starts_with_objects_that_are_off_and_keeps_them() {
        let mut app = App::new();
        app.add_plugin(crate::plugin);
        let scene = Scene::from_ron(SCENE).unwrap();
        let id = spawn(&mut app.world, &scene).unwrap();
        let world = &mut app.world;
        assert!(found(world, "Beside"));
        assert!(!found(world, "Inside"));

        // What is off is saved too, and still belongs to its parent.
        let saved = capture(world, Some(id)).unwrap();
        assert_eq!(saved.entities.len(), 3);
        assert!(saved.entities[0].components.contains_key(OFF));
        assert_eq!(saved.entities[1].parent, Some(0));

        let group = world
            .query_filtered::<Entity, (With<Off>, With<Disabled>)>()
            .single(world)
            .unwrap();
        // A copy is off as well.
        let made = copy(world, group).unwrap()[0].1;
        assert!(is_resting(world, made));
        set_active(world, group, true);
        assert!(found(world, "Inside"));
        set_active(world, group, false);
        assert!(!found(world, "Inside"));
    }
}
