//! Vehicles are put together from sheets, balls and boxes that go into each
//! other. What nobody can see of them is taken out after they are built, because
//! that takes longer than a picture may: on a thread of its own, while the whole
//! vehicle already shows. Browsers have no such thread and keep all of it.

use std::sync::Arc;

use bevy_ecs::prelude::*;
use real_clean::{clean_up, CleanUp, Part};
use real_engine::background::{alone, Task, Worker};
use real_engine::prelude::*;
use real_engine::remembered::Remembered;

use crate::shape::Skin;
use crate::{Garage, Key};

/// One part that moves on its own, by what covers it.
type Covers = Vec<(Skin, Handle<Mesh>, Arc<Mesh>)>;

#[derive(Default)]
pub(crate) struct Cleaning {
    /// Leaves everything in, for tests of the vehicles themselves.
    #[cfg(test)]
    pub is_off: bool,
    asked: Vec<Key>,
    worker: Worker<Work>,
}

impl Cleaning {
    pub fn ask(&mut self, key: Key) {
        #[cfg(test)]
        if self.is_off {
            return;
        }
        self.asked.push(key);
    }

    pub fn is_busy(&self) -> bool {
        !self.asked.is_empty() || self.worker.waiting() > 0
    }
}

struct Work {
    key: Key,
    parts: Vec<Covers>,
    cleaned: Vec<(Handle<Mesh>, Mesh)>,
}

impl Task for Work {
    fn step(&mut self) -> bool {
        /// By the vehicle, and which of its parts it is.
        static KNOWN: Remembered<(Key, usize), Vec<(usize, Mesh)>> = Remembered::new();
        let Some(covers) = self.parts.pop() else {
            return true;
        };
        let key = (self.key, self.parts.len());
        let cleaned = KNOWN.get(key, || alone(|| clean(&covers)));
        let placed = cleaned.into_iter().map(|(at, mesh)| (covers[at].1, mesh));
        self.cleaned.extend(placed);
        self.parts.is_empty()
    }
}

/// Every part only looks at itself: what moves can lay open what is behind it. Gives
/// the new meshes with their places in `covers`.
fn clean(covers: &Covers) -> Vec<(usize, Mesh)> {
    let parts = covers.iter().enumerate().map(|(index, (skin, _, mesh))| {
        let mut part = Part::new(Mesh::clone(mesh), index as u32);
        part.both_sides = matches!(skin, Skin::Cloth | Skin::Flag | Skin::Skull | Skin::Blur);
        // Holes in cloth, and what is behind quick blades.
        part.see_through = matches!(skin, Skin::Flag | Skin::Skull | Skin::Blur);
        // Colors are in the corners. These have no picture.
        part.pictured = !matches!(skin, Skin::Glass | Skin::Candle);
        part
    });
    let parts: Vec<Part> = parts.collect();
    let (meshes, _) = clean_up(&parts, &CleanUp::light());
    let meshes = meshes.into_iter();
    meshes
        .map(|cleaned| (cleaned.material as usize, cleaned.mesh))
        .collect()
}

/// Shows what is finished and begins with the next vehicle.
pub(crate) fn tidy(mut garage: ResMut<Garage>, mut meshes: ResMut<Assets<Mesh>>) {
    let garage = garage.bypass_change_detection();
    if garage.cleaning.worker.waiting() > 0 {
        for done in garage.cleaning.worker.collect(0.0) {
            // Its meshes can belong to another vehicle by now.
            let is_known = garage.known.iter().any(|(key, _)| *key == done.task.key);
            if done.broken || !is_known {
                continue;
            }
            for (place, mesh) in done.task.cleaned {
                meshes.set(place, mesh);
            }
        }
    }
    // One at a time, the newest first: pulling a slider makes many that are
    // gone again at once.
    while garage.cleaning.worker.waiting() == 0 {
        let Some(asked) = garage.cleaning.asked.pop() else {
            return;
        };
        let Some((key, parts)) = garage.known.iter().find(|(key, _)| *key == asked) else {
            continue;
        };
        let mut all: Vec<Covers> = Vec::new();
        for (.., covers) in parts {
            for version in [0, 1] {
                let get = |(skin, both): &(Skin, [Handle<Mesh>; 2])| {
                    let mesh = both[version];
                    Some((*skin, mesh, meshes.get_shared(mesh)?))
                };
                let covers: Covers = covers.iter().filter_map(get).collect();
                // The wheels of a car share theirs.
                let first = covers.first().map(|(_, mesh, _)| *mesh);
                let is_new = |known: &Covers| known.first().map(|(_, mesh, _)| *mesh) != first;
                if first.is_some() && all.iter().all(is_new) {
                    all.push(covers);
                }
            }
        }
        garage.cleaning.worker.add(Work {
            key: *key,
            parts: all,
            cleaned: Vec::new(),
        });
    }
}
