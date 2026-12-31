use std::collections::BTreeMap;
use std::sync::Arc;

use real_engine::prelude::*;
use ron::value::RawValue;
use serde::{de::DeserializeOwned, Serialize};

use crate::value::{Choices, Value};

/// Why a component could not be saved or loaded.
pub type LoadError = String;

type SaveFn = dyn Fn(&World, Entity) -> Result<Option<Box<RawValue>>, LoadError> + Send + Sync;
type LoadFn = dyn Fn(&mut World, Entity, &RawValue) -> Result<(), LoadError> + Send + Sync;

type OpenFn = dyn Fn(&RawValue) -> Result<(Value, Choices), LoadError> + Send + Sync;
type CloseFn = dyn Fn(&Value) -> Result<Box<RawValue>, LoadError> + Send + Sync;

#[derive(Clone)]
pub(crate) struct Entry {
    pub save: Arc<SaveFn>,
    pub load: Arc<LoadFn>,
    remove: fn(&mut World, Entity),
    has: fn(&World, Entity) -> bool,
    open: Arc<OpenFn>,
    close: Arc<CloseFn>,
}

/// What a field means, for editing it comfortably.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Hint {
    /// A linear color.
    Color,
    /// Radians.
    Angle,
    Range(f32, f32),
    /// The name of an asset.
    Mesh,
    Material,
    Image,
    Sound,
    Font,
    /// Ground made of volume.
    Terrain,
    /// A graph of nodes that builds a model.
    Geometry,
    /// A level painted with tiles.
    Tilemap,
    Animation,
    /// The name of an icon.
    Icon,
    /// Text with several lines.
    Paragraph,
    /// Numbers of a list that are switched on, from 1 up to this one.
    Numbers(u32),
}

/// Components that scenes can save, by the name used in the file.
#[derive(Resource, Default, Clone)]
pub struct Registry {
    pub(crate) entries: BTreeMap<String, Entry>,
    hints: BTreeMap<String, Hint>,
}

impl Registry {
    /// Registers a component that is stored as it is. Keep `name` stable,
    /// because scene files contain it.
    pub fn register<T>(&mut self, name: &str) -> &mut Self
    where
        T: Component + Serialize + DeserializeOwned,
    {
        self.register_with::<T, T>(
            name,
            |world, entity| {
                let Some(component) = world.get::<T>(entity) else {
                    return Ok(None);
                };
                RawValue::from_rust(component)
                    .map(Some)
                    .map_err(|error| error.to_string())
            },
            |world, entity, value| {
                let component: T = value.into_rust().map_err(|error| error.to_string())?;
                world.entity_mut(entity).insert(component);
                Ok(())
            },
        )
    }

    /// Registers a component that is stored in a different form, given by
    /// `to_file` and `from_file`. Used where the component holds asset handles.
    pub fn register_as<T, F>(
        &mut self,
        name: &str,
        to_file: impl Fn(&World, &T) -> Result<F, LoadError> + Send + Sync + 'static,
        from_file: impl Fn(&World, F) -> Result<T, LoadError> + Send + Sync + 'static,
    ) -> &mut Self
    where
        T: Component,
        F: Serialize + DeserializeOwned,
    {
        self.register_with::<T, F>(
            name,
            move |world, entity| {
                let Some(component) = world.get::<T>(entity) else {
                    return Ok(None);
                };
                RawValue::from_rust(&to_file(world, component)?)
                    .map(Some)
                    .map_err(|error| error.to_string())
            },
            move |world, entity, value| {
                let file: F = value.into_rust().map_err(|error| error.to_string())?;
                let component = from_file(world, file)?;
                world.entity_mut(entity).insert(component);
                Ok(())
            },
        )
    }

    fn register_with<T: Component, F: Serialize + DeserializeOwned>(
        &mut self,
        name: &str,
        save: impl Fn(&World, Entity) -> Result<Option<Box<RawValue>>, LoadError>
            + Send
            + Sync
            + 'static,
        load: impl Fn(&mut World, Entity, &RawValue) -> Result<(), LoadError> + Send + Sync + 'static,
    ) -> &mut Self {
        let entry = Entry {
            save: Arc::new(save),
            load: Arc::new(move |world, entity, value| {
                crate::builtin::expect_cameras(world, value.get_ron());
                load(world, entity, value)
            }),
            remove: |world, entity| {
                world.entity_mut(entity).remove::<T>();
            },
            has: |world, entity| world.get::<T>(entity).is_some(),
            open: Arc::new(|text| {
                let data: F = text.into_rust().map_err(|error| error.to_string())?;
                Value::describe(&data).map_err(|error| error.to_string())
            }),
            close: Arc::new(|value| {
                let data: F = value.build().map_err(|error| error.to_string())?;
                RawValue::from_rust(&data).map_err(|error| error.to_string())
            }),
        };
        if self.entries.insert(name.into(), entry).is_some() {
            log::warn!("component `{name}` was registered twice");
        }
        self
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }

    /// Tells editors what a field means. `field` is a path such as
    /// `Camera.projection.fov_y`, with `*` for any list item. Choices of an
    /// enum are not part of the path.
    pub fn hint(&mut self, field: &str, hint: Hint) -> &mut Self {
        self.hints.insert(field.into(), hint);
        self
    }

    pub fn hint_for(&self, field: &str) -> Option<Hint> {
        self.hints.get(field).copied()
    }

    fn entry(&self, name: &str) -> Result<&Entry, LoadError> {
        self.entries
            .get(name)
            .ok_or_else(|| format!("there is no component named `{name}`"))
    }

    /// Adds or replaces a component, given as in a scene file.
    pub fn insert(
        &self,
        world: &mut World,
        entity: Entity,
        name: &str,
        text: &RawValue,
    ) -> Result<(), LoadError> {
        (self.entry(name)?.load)(world, entity, text)
    }

    /// A component as in a scene file, or `None` if the entity does not have it.
    pub fn read(
        &self,
        world: &World,
        entity: Entity,
        name: &str,
    ) -> Result<Option<Box<RawValue>>, LoadError> {
        (self.entry(name)?.save)(world, entity)
    }

    /// Whether an entity has the component, without reading it.
    pub fn has(&self, world: &World, entity: Entity, name: &str) -> Result<bool, LoadError> {
        Ok((self.entry(name)?.has)(world, entity))
    }

    pub fn remove(&self, world: &mut World, entity: Entity, name: &str) {
        if let Ok(entry) = self.entry(name) {
            (entry.remove)(world, entity);
        }
    }

    /// Turns a component from a scene file into an editable tree, together with
    /// the choices of the enums in it.
    pub fn open(&self, name: &str, text: &RawValue) -> Result<(Value, Choices), LoadError> {
        (self.entry(name)?.open)(text)
    }

    /// The reverse of [`Self::open`]. [`Value::Default`] gives a new component.
    pub fn close(&self, name: &str, value: &Value) -> Result<Box<RawValue>, LoadError> {
        (self.entry(name)?.close)(value)
    }
}
