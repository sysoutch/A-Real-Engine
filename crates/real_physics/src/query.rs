use bevy_ecs::prelude::*;
use real_engine::glam::{Quat, Vec3};

use crate::components::{ColliderShape, Dimension};
use crate::{dim2, dim3};

/// Both simulations. Use it to ask what is where.
///
/// Answers describe the world as of the last fixed step, so something spawned
/// or moved since then is not seen in its new place yet. 2D ignores Z.
#[derive(Resource, Default)]
pub struct Physics {
    pub(crate) d2: dim2::Simulation,
    pub(crate) d3: dim3::Simulation,
}

/// What a query may hit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicsFilter {
    /// Only colliders with a membership in this mask.
    pub mask: u32,
    /// Also hit sensors.
    pub sensors: bool,
    /// Ignore this collider, or all colliders of this body.
    pub exclude: Option<Entity>,
}

impl Default for PhysicsFilter {
    fn default() -> Self {
        Self {
            mask: u32::MAX,
            sensors: false,
            exclude: None,
        }
    }
}

impl PhysicsFilter {
    pub fn mask(mask: u32) -> Self {
        Self {
            mask,
            ..Self::default()
        }
    }

    pub fn excluding(mut self, entity: Entity) -> Self {
        self.exclude = Some(entity);
        self
    }

    pub fn with_sensors(mut self) -> Self {
        self.sensors = true;
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhysicsHit {
    /// The entity with the collider.
    pub entity: Entity,
    pub point: Vec3,
    /// Points away from the surface that was hit. Zero when starting inside it.
    pub normal: Vec3,
    /// How far the ray or shape travelled.
    pub distance: f32,
}

/// Calls the same method on the right simulation.
macro_rules! dispatch {
    ($self:ident, $dimension:expr, $method:ident($($arg:expr),*)) => {
        match $dimension {
            Dimension::D2 => $self.d2.$method($($arg),*),
            Dimension::D3 => $self.d3.$method($($arg),*),
        }
    };
}

impl Physics {
    /// The closest hit along a ray. `direction` may have any length.
    pub fn raycast(
        &self,
        dimension: Dimension,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        filter: PhysicsFilter,
    ) -> Option<PhysicsHit> {
        dispatch!(
            self,
            dimension,
            raycast(origin, direction, max_distance, &filter)
        )
    }

    /// Every hit along a ray, closest first.
    pub fn raycast_all(
        &self,
        dimension: Dimension,
        origin: Vec3,
        direction: Vec3,
        max_distance: f32,
        filter: PhysicsFilter,
    ) -> Vec<PhysicsHit> {
        dispatch!(
            self,
            dimension,
            raycast_all(origin, direction, max_distance, &filter)
        )
    }

    /// Moves a shape along `direction` and returns the first thing it touches.
    #[allow(clippy::too_many_arguments)]
    pub fn shape_cast(
        &self,
        dimension: Dimension,
        shape: &ColliderShape,
        position: Vec3,
        rotation: Quat,
        direction: Vec3,
        max_distance: f32,
        filter: PhysicsFilter,
    ) -> Option<PhysicsHit> {
        dispatch!(
            self,
            dimension,
            shape_cast(shape, position, rotation, direction, max_distance, &filter)
        )
    }

    /// Every collider that overlaps a shape.
    pub fn overlap(
        &self,
        dimension: Dimension,
        shape: &ColliderShape,
        position: Vec3,
        rotation: Quat,
        filter: PhysicsFilter,
    ) -> Vec<Entity> {
        dispatch!(self, dimension, overlap(shape, position, rotation, &filter))
    }

    /// Every collider that contains a point, for example under the mouse.
    pub fn overlap_point(
        &self,
        dimension: Dimension,
        point: Vec3,
        filter: PhysicsFilter,
    ) -> Vec<Entity> {
        dispatch!(self, dimension, overlap_point(point, &filter))
    }

    /// The body a collider belongs to. Level geometry is its own body.
    pub fn body_of(&self, collider: Entity) -> Option<Entity> {
        self.d3
            .body_of(collider)
            .or_else(|| self.d2.body_of(collider))
    }

    /// Mass of a body in kilograms.
    pub fn mass(&self, body: Entity) -> Option<f32> {
        self.d3.mass(body).or_else(|| self.d2.mass(body))
    }

    /// Number of simulated bodies, counting level geometry.
    pub fn body_count(&self, dimension: Dimension) -> usize {
        dispatch!(self, dimension, body_count())
    }
}
