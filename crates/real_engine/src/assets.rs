use std::collections::HashMap;
use std::marker::PhantomData;

use bevy_ecs::prelude::Resource;

/// A cheap reference to an asset stored in [`Assets`].
pub struct Handle<T> {
    pub(crate) index: u32,
    marker: PhantomData<fn() -> T>,
}

impl<T> Clone for Handle<T> {
    fn clone(&self) -> Self {
        *self
    }
}
impl<T> Copy for Handle<T> {}
impl<T> PartialEq for Handle<T> {
    fn eq(&self, other: &Self) -> bool {
        self.index == other.index
    }
}
impl<T> Eq for Handle<T> {}
impl<T> std::hash::Hash for Handle<T> {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        self.index.hash(state);
    }
}
impl<T> std::fmt::Debug for Handle<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "Handle({})", self.index)
    }
}

struct Slot<T> {
    value: T,
    version: u64,
}

#[derive(Resource)]
pub struct Assets<T: Send + Sync + 'static> {
    slots: Vec<Slot<T>>,
    names: HashMap<String, u32>,
}

impl<T: Send + Sync + 'static> Default for Assets<T> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            names: HashMap::new(),
        }
    }
}

impl<T: Send + Sync + 'static> Assets<T> {
    pub fn add(&mut self, value: T) -> Handle<T> {
        self.slots.push(Slot { value, version: 0 });
        Handle {
            index: self.slots.len() as u32 - 1,
            marker: PhantomData,
        }
    }

    /// Adds an asset that scene files can refer to by name. Using a name again
    /// replaces the old asset, and existing handles show the new one.
    pub fn add_named(&mut self, name: impl Into<String>, value: T) -> Handle<T> {
        let name = name.into();
        if let Some(handle) = self.find(&name) {
            if let Some(current) = self.get_mut(handle) {
                *current = value;
            }
            return handle;
        }
        let handle = self.add(value);
        self.names.insert(name, handle.index);
        handle
    }

    pub fn find(&self, name: &str) -> Option<Handle<T>> {
        self.names.get(name).map(|&index| Handle {
            index,
            marker: PhantomData,
        })
    }

    pub fn name(&self, handle: Handle<T>) -> Option<&str> {
        self.names
            .iter()
            .find(|(_, &index)| index == handle.index)
            .map(|(name, _)| name.as_str())
    }

    pub fn get(&self, handle: Handle<T>) -> Option<&T> {
        self.slots
            .get(handle.index as usize)
            .map(|slot| &slot.value)
    }

    /// Also marks the asset as changed, so it is uploaded to the GPU again.
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T> {
        self.slots.get_mut(handle.index as usize).map(|slot| {
            slot.version += 1;
            &mut slot.value
        })
    }

    pub(crate) fn versioned(&self, index: u32) -> Option<(&T, u64)> {
        self.slots
            .get(index as usize)
            .map(|slot| (&slot.value, slot.version))
    }
}
