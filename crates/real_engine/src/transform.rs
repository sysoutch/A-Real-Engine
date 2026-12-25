use bevy_ecs::prelude::*;
use glam::{Mat4, Quat, Vec3};
use serde::{Deserialize, Serialize};

/// Position, rotation and scale relative to the parent. In 2D, `translation.z`
/// is the draw layer.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(GlobalTransform)]
#[serde(default)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

/// Marks what the engine makes anew while the game runs, such as the letters
/// of a text. It is not saved, and tools do not show it.
#[derive(Component, Debug, Clone, Copy, Default)]
pub struct Generated;

impl Default for Transform {
    fn default() -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }
}

impl Transform {
    pub fn from_xyz(x: f32, y: f32, z: f32) -> Self {
        Self::from_translation(Vec3::new(x, y, z))
    }

    pub fn from_translation(translation: Vec3) -> Self {
        Self {
            translation,
            ..Self::default()
        }
    }

    pub fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    pub fn with_scale(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }

    /// Turns so that -Z points at `target`.
    pub fn looking_at(mut self, target: Vec3, up: Vec3) -> Self {
        let forward = (target - self.translation).normalize_or(Vec3::NEG_Z);
        let right = forward
            .cross(up)
            .try_normalize()
            .unwrap_or_else(|| forward.any_orthonormal_vector());
        let up = right.cross(forward);
        self.rotation = Quat::from_mat3(&glam::Mat3::from_cols(right, up, -forward));
        self
    }

    /// The place that is `part` (0 to 1) of the way to `other`.
    pub fn lerp(&self, other: &Self, part: f32) -> Self {
        Self {
            translation: self.translation.lerp(other.translation, part),
            rotation: self.rotation.slerp(other.rotation, part),
            scale: self.scale.lerp(other.scale, part),
        }
    }

    pub fn forward(&self) -> Vec3 {
        self.rotation * Vec3::NEG_Z
    }

    pub fn right(&self) -> Vec3 {
        self.rotation * Vec3::X
    }

    pub fn matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.rotation, self.translation)
    }
}

/// World-space transform, computed from the hierarchy after every update.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct GlobalTransform(pub Mat4);

/// Places an object by a matrix instead of its [`Transform`], for what works out
/// places on its own. It can also be slanted.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
#[require(Transform)]
pub struct FixedMatrix(pub Mat4);

impl GlobalTransform {
    pub fn translation(&self) -> Vec3 {
        self.0.w_axis.truncate()
    }
}

/// Brings every [`GlobalTransform`] up to date now, for whoever cannot wait for
/// the end of the frame.
pub fn update_places(world: &mut World) {
    let updated = world.run_system_cached(propagate_transforms);
    updated.expect("only needs components that always exist");
}

pub(crate) fn propagate_transforms(
    roots: Query<(Entity, &Transform), Without<ChildOf>>,
    nodes: Query<(&Transform, Option<&FixedMatrix>, Option<&Children>)>,
    mut globals: Query<&mut GlobalTransform>,
    mut stack: Local<Vec<(Entity, Mat4)>>,
) {
    stack.extend(roots.iter().map(|(entity, _)| (entity, Mat4::IDENTITY)));
    while let Some((entity, parent)) = stack.pop() {
        let Ok((transform, fixed, children)) = nodes.get(entity) else {
            continue;
        };
        let world = parent * fixed.map_or_else(|| transform.matrix(), |fixed| fixed.0);
        if let Ok(mut global) = globals.get_mut(entity) {
            global.set_if_neq(GlobalTransform(world));
        }
        if let Some(children) = children {
            stack.extend((**children).iter().map(|&child| (child, world)));
        }
    }
}

/// Where something is right now. [`GlobalTransform`] is as old as the last frame.
pub fn world_matrix(world: &World, entity: Entity) -> Mat4 {
    let own = |entity| {
        if let Some(fixed) = world.get::<FixedMatrix>(entity) {
            return fixed.0;
        }
        world
            .get::<Transform>(entity)
            .map_or(Mat4::IDENTITY, |own| own.matrix())
    };
    let mut matrix = own(entity);
    let mut current = entity;
    while let Some(parent) = world.get::<ChildOf>(current) {
        current = parent.parent();
        matrix = own(current) * matrix;
    }
    matrix
}
