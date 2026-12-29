//! Sprites that stand in a 3D world, like figures cut out of paper: light and
//! shadows fall on them, they cast shadows, and they turn to whoever looks.

use std::collections::HashMap;

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use glam::{Mat3, Mat4, Vec2, Vec3, Vec4};
use serde::{Deserialize, Serialize};

use super::{
    ArtStyle, Camera, Image, Material, Mesh, MeshRenderer, NormalImages, PixelImages, Projection,
    Sprite, SpriteViews, Transparency, Vertex,
};
use crate::assets::{Assets, Handle};

/// Makes a [`Sprite`] stand in a 3D world. Without it, sprites are for flat
/// worlds: nothing shines on them but a [`Light2d`](super::Light2d), and what is
/// see-through in their picture is sorted as a whole.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Sprite)]
#[serde(default)]
pub struct Standing {
    /// Turns to the camera. Otherwise it stays as its object is turned, such as a
    /// sign or a fence, and shows its back from behind. With [`SpriteViews`] that is the
    /// picture from behind, and the pictures between are not shown.
    pub turns: bool,
    /// How far it leans back when it is looked at from above, from 0, always
    /// upright, to 1, straight to the camera. Only if it turns.
    pub lean: f32,
}

impl Default for Standing {
    fn default() -> Self {
        Self {
            turns: true,
            lean: 0.5,
        }
    }
}

/// More see-through than this is a hole.
const HOLE: f32 = 0.5;
/// Paper does not shine.
const ROUGHNESS: f32 = 0.95;
/// How far the light sees it lean back. Straight upright, a picture would be dark
/// whenever the sun is behind it or high up.
const LIT_FROM_ABOVE: f32 = 1.0;

impl Standing {
    /// Where its picture is for a camera, with the size of the sprite left out. It
    /// turns around the middle of its lower edge, where it stands.
    pub(super) fn matrix(&self, model: Mat4, size: Vec2, camera: &Camera, eye: Mat4) -> Mat4 {
        if !self.turns {
            return model;
        }
        let (scale, _, place) = model.to_scale_rotation_translation();
        let foot = Vec3::NEG_Y * size.y * scale.y * 0.5;
        let back = eye.z_axis.truncate();
        let toward = match camera.projection {
            Projection::Perspective { .. } => eye.w_axis.truncate() - (place + foot),
            _ => back,
        };
        let flat = Vec3::new(toward.x, 0.0, toward.z);
        // From straight above, up in the picture is what is up on the screen.
        let flat = flat.try_normalize().unwrap_or_else(|| {
            let up = eye.y_axis.truncate();
            Vec3::new(-up.x, 0.0, -up.z).normalize_or(Vec3::Z)
        });
        let ahead = flat
            .lerp(toward.normalize_or(flat), self.lean.clamp(0.0, 1.0))
            .normalize_or(flat);
        let right = Vec3::Y.cross(flat);
        let turn = Mat3::from_cols(right, ahead.cross(right), ahead);
        Mat4::from_translation(place + foot)
            * Mat4::from_mat3(turn)
            * Mat4::from_scale(scale)
            * Mat4::from_translation(-foot / scale.max(Vec3::splat(1e-6)))
    }
}

/// What a [`Standing`] sprite is drawn with. The engine keeps it up to date.
#[derive(Component, Debug, Clone, Copy)]
pub struct StandingLook(pub(super) MeshRenderer);

/// The image, its normals, whether light falls on it, and what is in the image if it is
/// seen from all around, see [`SpriteViews`].
type Dressed = (Option<u32>, Option<u32>, bool, Option<[[u32; 4]; 4]>);

/// Shapes and materials that standing sprites share.
#[derive(Resource, Debug, Default)]
pub(crate) struct StandingParts {
    shapes: HashMap<[u32; 6], Handle<Mesh>>,
    materials: HashMap<Dressed, Handle<Material>>,
}

impl StandingParts {
    /// All shapes and materials so far, also those of the other style.
    pub fn all(
        &self,
    ) -> (
        impl Iterator<Item = Handle<Mesh>> + '_,
        impl Iterator<Item = Handle<Material>> + '_,
    ) {
        let shapes = self.shapes.values().copied();
        (shapes, self.materials.values().copied())
    }
}

fn shape(size: Vec2, region: Vec4) -> Mesh {
    let normal = Vec3::new(0.0, LIT_FROM_ABOVE, 1.0).normalize();
    let corner = |x: f32, y: f32| {
        let place = Vec3::new((x - 0.5) * size.x, (0.5 - y) * size.y, 0.0);
        let uv = Vec2::new(
            region.x + (region.z - region.x) * x,
            region.y + (region.w - region.y) * y,
        );
        Vertex::new(place, normal, uv)
    };
    Mesh {
        vertices: vec![
            corner(0.0, 1.0),
            corner(1.0, 1.0),
            corner(1.0, 0.0),
            corner(0.0, 0.0),
        ],
        indices: vec![0, 1, 2, 0, 2, 3],
        ..Default::default()
    }
}

/// Gives every standing sprite the shape and the material for its picture. The material
/// for the other style is made too, and all of it for sprites that are switched off, so
/// that it is there when it is needed.
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub(crate) fn dress_standing_sprites(
    mut commands: Commands,
    mut parts: ResMut<StandingParts>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    style: Option<Res<ArtStyle>>,
    pixels: Option<Res<PixelImages>>,
    normals: Option<Res<NormalImages>>,
    sprites: Query<
        (Entity, &Sprite, Option<&SpriteViews>, Option<&StandingLook>),
        (With<Standing>, Allow<Disabled>),
    >,
    old: Query<Entity, (With<StandingLook>, Without<Standing>, Allow<Disabled>)>,
) {
    for entity in &old {
        commands.entity(entity).remove::<StandingLook>();
    }
    let in_pixels = style.is_some_and(|style| *style == ArtStyle::PixelArt);
    for (entity, sprite, views, look) in &sprites {
        let mut region = match views {
            // Its program finds the part of the image.
            Some(_) => Vec4::new(0.0, 0.0, 1.0, 1.0),
            None => sprite.region,
        };
        if sprite.flip_x && views.is_none() {
            (region.x, region.z) = (region.z, region.x);
        }
        if sprite.flip_y && views.is_none() {
            (region.y, region.w) = (region.w, region.y);
        }
        let key = [
            sprite.size.x,
            sprite.size.y,
            region.x,
            region.y,
            region.z,
            region.w,
        ]
        .map(f32::to_bits);
        let mesh = *parts
            .shapes
            .entry(key)
            .or_insert_with(|| meshes.add(shape(sprite.size, region)));
        let other = |image: Handle<Image>| pixels.as_ref()?.get(image);
        let mut material_for = |image: Option<Handle<Image>>, softly: bool| {
            let views = views.map(|views| views.sheet(sprite.size, softly));
            let bumps = image.and_then(|image| normals.as_ref()?.get(image));
            let key = (
                image.map(|image| image.index),
                bumps.map(|bumps| bumps.index),
                sprite.unlit,
                views.map(|views| views.map(|row| row.to_array().map(f32::to_bits))),
            );
            *parts.materials.entry(key).or_insert_with(|| {
                let mut material = Material::lit(Vec4::ONE);
                material.params.y = ROUGHNESS;
                material.texture = image;
                material.normal_texture = bumps;
                material.transparency = Transparency::Cutout(HOLE);
                material.double_sided = true;
                material.unlit = sprite.unlit;
                material.views = views;
                materials.add(material)
            })
        };
        let plain = material_for(sprite.image, true);
        let pixel = sprite.image.and_then(other);
        let pixel = pixel.map(|image| material_for(Some(image), false));
        let material = pixel.filter(|_| in_pixels).unwrap_or(plain);
        let same = |look: &StandingLook| look.0.mesh == mesh && look.0.material == material;
        if !look.is_some_and(same) {
            let look = StandingLook(MeshRenderer { mesh, material });
            commands.entity(entity).insert(look);
        }
    }
}

#[cfg(test)]
mod tests {
    use glam::Quat;

    use super::*;
    use crate::transform::Transform;

    fn seen_from(place: Vec3, lean: f32) -> Mat4 {
        let eye = Transform::from_translation(place).looking_at(Vec3::ZERO, Vec3::Y);
        let standing = Standing { turns: true, lean };
        let model = Mat4::from_rotation_translation(Quat::from_rotation_y(1.0), Vec3::Y);
        standing.matrix(model, Vec2::new(1.0, 2.0), &Camera::default(), eye.matrix())
    }

    #[test]
    fn they_turn_to_the_camera_and_keep_their_feet_on_the_ground() {
        for place in [
            Vec3::new(5.0, 0.5, 0.0),
            Vec3::new(-3.0, 4.0, -6.0),
            Vec3::new(0.1, 9.0, 0.0),
        ] {
            for lean in [0.0, 0.5, 1.0] {
                let matrix = seen_from(place, lean);
                let foot = matrix.transform_point3(Vec3::NEG_Y);
                assert!(foot.length() < 1e-4, "{place} {lean}: {foot}");
                let ahead = matrix.transform_vector3(Vec3::Z);
                assert!(ahead.dot(place) > 0.0, "{place} {lean}: {ahead}");
                assert!(matrix.determinant() > 0.9);
            }
        }
        let upright = seen_from(Vec3::new(0.0, 8.0, 4.0), 0.0);
        assert!(upright.y_axis.truncate().abs_diff_eq(Vec3::Y, 1e-4));
    }
}
