use std::collections::BTreeMap;
use std::sync::Arc;

use real_engine::prelude::*;
use ron::value::RawValue;
use serde::{de::DeserializeOwned, Serialize};

/// Why a component could not be saved or loaded.
pub type LoadError = String;

type SaveFn = dyn Fn(&World, Entity) -> Result<Option<Box<RawValue>>, LoadError> + Send + Sync;
type LoadFn = dyn Fn(&mut World, Entity, &RawValue) -> Result<(), LoadError> + Send + Sync;

#[derive(Clone)]
pub(crate) struct Entry {
    pub save: Arc<SaveFn>,
    pub load: Arc<LoadFn>,
}

/// Components that scenes can save, by the name used in the file.
#[derive(Resource, Default, Clone)]
pub struct Registry {
    pub(crate) entries: BTreeMap<String, Entry>,
}

impl Registry {
    /// Registers a component that is stored as it is. Keep `name` stable,
    /// because scene files contain it.
    pub fn register<T>(&mut self, name: &str) -> &mut Self
    where
        T: Component + Serialize + DeserializeOwned,
    {
        self.register_with(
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
        self.register_with(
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

    fn register_with(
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
            load: Arc::new(load),
        };
        if self.entries.insert(name.into(), entry).is_some() {
            log::warn!("component `{name}` was registered twice");
        }
        self
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.entries.keys().map(String::as_str)
    }
}
