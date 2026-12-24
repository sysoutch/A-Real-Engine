//! What things that lie on the ground and things that grow on it know about each
//! other.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use bevy_ecs::prelude::{Component, Entity, Resource};
use glam::{Vec2, Vec3};

use super::Mesh;

/// Where paths lie, so that no grass grows there.
#[derive(Resource, Debug, Clone, Default)]
pub struct PathPlaces {
    /// Another number whenever one of them changes.
    pub version: u64,
    all: Vec<(Entity, Vec<Vec3>, f32)>,
}

impl PathPlaces {
    /// `line` is the middle of the path in the world, and `half` how far it
    /// reaches to each side. Without a line it is forgotten.
    pub fn set(&mut self, owner: Entity, line: Vec<Vec3>, half: f32) {
        self.all.retain(|(other, ..)| *other != owner);
        if !line.is_empty() {
            self.all.push((owner, line, half));
        }
        self.version += 1;
    }

    /// Whether a path lies here.
    pub fn covers(&self, at: Vec3) -> bool {
        self.near(at, at).is_some_and(|near| near.covers(at))
    }

    /// The parts of paths that go through a box. `None` if there are none.
    pub fn near(&self, low: Vec3, high: Vec3) -> Option<PathsNear> {
        let mut parts = Vec::new();
        for (_, line, half) in &self.all {
            for pair in line.windows(2) {
                let (from, to) = (pair[0].min(pair[1]) - *half, pair[0].max(pair[1]) + *half);
                if from.x <= high.x && to.x >= low.x && from.z <= high.z && to.z >= low.z {
                    parts.push((pair[0], pair[1], *half));
                }
            }
        }
        (!parts.is_empty()).then_some(PathsNear(parts))
    }
}

/// See [`PathPlaces::near`].
pub struct PathsNear(Vec<(Vec3, Vec3, f32)>);

impl PathsNear {
    pub fn covers(&self, at: Vec3) -> bool {
        let flat = |at: Vec3| Vec2::new(at.x, at.z);
        self.0.iter().any(|(from, to, half)| {
            let way = flat(*to) - flat(*from);
            let part = (flat(at) - flat(*from)).dot(way) / way.length_squared().max(1e-9);
            let next = from.lerp(*to, part.clamp(0.0, 1.0));
            // Another floor of the same place has its own grass.
            flat(at).distance(flat(next)) < *half && (at.y - next.y).abs() < 4.0
        })
    }
}

/// Ground that shows simpler meshes from afar tells here what it looks like
/// close by, for things that have to lie on it.
#[derive(Component, Clone)]
pub struct FineGround {
    /// Another number for every shape.
    pub version: u64,
    make: Arc<dyn Fn() -> Mesh + Send + Sync>,
}

impl FineGround {
    pub fn new(make: impl Fn() -> Mesh + Send + Sync + 'static) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            version: NEXT.fetch_add(1, Ordering::Relaxed),
            make: Arc::new(make),
        }
    }

    pub fn mesh(&self) -> Mesh {
        (self.make)()
    }
}
