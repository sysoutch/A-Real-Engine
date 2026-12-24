use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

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

/// Versions are never used twice, so copies of [`Assets`] that change in
/// different ways can share one renderer.
fn next_version() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

struct Slot<T> {
    value: Arc<T>,
    version: u64,
}

impl<T> Slot<T> {
    fn new(value: T) -> Self {
        Self {
            value: Arc::new(value),
            version: next_version(),
        }
    }
}

/// A clone keeps all handles and names valid. It is cheap, because both share
/// the assets until one of them changes.
#[derive(Resource)]
pub struct Assets<T: Send + Sync + 'static> {
    slots: Vec<Slot<T>>,
    names: HashMap<String, u32>,
}

impl<T: Send + Sync + 'static> Clone for Assets<T> {
    fn clone(&self) -> Self {
        let slots = self.slots.iter().map(|slot| Slot {
            value: slot.value.clone(),
            version: slot.version,
        });
        Self {
            slots: slots.collect(),
            names: self.names.clone(),
        }
    }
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
        self.slots.push(Slot::new(value));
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
            self.slots[handle.index as usize] = Slot::new(value);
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

    /// All names, in alphabetical order.
    pub fn names(&self) -> Vec<&str> {
        let mut names: Vec<_> = self.names.keys().map(String::as_str).collect();
        names.sort_unstable();
        names
    }

    pub fn get(&self, handle: Handle<T>) -> Option<&T> {
        self.slots
            .get(handle.index as usize)
            .map(|slot| &*slot.value)
    }

    /// Also marks the asset as changed, so it is uploaded to the GPU again.
    pub fn get_mut(&mut self, handle: Handle<T>) -> Option<&mut T>
    where
        T: Clone,
    {
        self.slots.get_mut(handle.index as usize).map(|slot| {
            slot.version = next_version();
            Arc::make_mut(&mut slot.value)
        })
    }

    /// Puts something else in the place of an asset. Unlike with
    /// [`Self::get_mut`], the old one is never copied.
    pub fn set(&mut self, handle: Handle<T>, value: T) {
        if let Some(slot) = self.slots.get_mut(handle.index as usize) {
            *slot = Slot::new(value);
        }
    }

    /// Changes whenever the asset does.
    pub fn version(&self, handle: Handle<T>) -> Option<u64> {
        self.slots
            .get(handle.index as usize)
            .map(|slot| slot.version)
    }

    /// How many there are. Assets are never taken away, so this only grows.
    pub(crate) fn count(&self) -> usize {
        self.slots.len()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (Handle<T>, &T)> {
        self.slots.iter().zip(0..).map(|(slot, index)| {
            let marker = PhantomData;
            (Handle { index, marker }, &*slot.value)
        })
    }

    /// The same asset without a copy, for work in the background.
    pub fn get_shared(&self, handle: Handle<T>) -> Option<Arc<T>> {
        self.shared(handle.index).map(|(value, _)| value)
    }

    /// The asset itself, for work in the background, and its version.
    pub(crate) fn shared(&self, index: u32) -> Option<(Arc<T>, u64)> {
        self.slots
            .get(index as usize)
            .map(|slot| (slot.value.clone(), slot.version))
    }

    pub(crate) fn versioned(&self, index: u32) -> Option<(&T, u64)> {
        self.slots
            .get(index as usize)
            .map(|slot| (&*slot.value, slot.version))
    }
}
