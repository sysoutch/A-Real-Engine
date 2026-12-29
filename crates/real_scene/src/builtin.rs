//! The engine's own components.

use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

use crate::registry::{Hint, LoadError, Registry};

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct MeshRendererFile {
    mesh: String,
    material: String,
}

impl Default for MeshRendererFile {
    fn default() -> Self {
        Self {
            mesh: "cube".into(),
            material: "default".into(),
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct LowPolyFile {
    mesh: String,
    material: String,
    distance: f32,
}

impl Default for LowPolyFile {
    fn default() -> Self {
        Self {
            mesh: "cube".into(),
            material: "default".into(),
            distance: 0.0,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
struct SpriteFile {
    image: Option<String>,
    size: Vec2,
    color: Vec4,
    region: Vec4,
    flip_x: bool,
    flip_y: bool,
    unlit: bool,
}

impl Default for SpriteFile {
    fn default() -> Self {
        let sprite = Sprite::default();
        Self {
            image: None,
            size: sprite.size,
            color: sprite.color,
            region: sprite.region,
            flip_x: sprite.flip_x,
            flip_y: sprite.flip_y,
            unlit: sprite.unlit,
        }
    }
}

/// The name an asset is saved under.
pub fn name_of<T: Send + Sync + 'static>(
    world: &World,
    handle: Handle<T>,
    kind: &str,
) -> Result<String, LoadError> {
    world
        .resource::<Assets<T>>()
        .name(handle)
        .map(String::from)
        .ok_or_else(|| format!("the {kind} has no name; add it with `Assets::add_named`"))
}

pub fn find<T: Send + Sync + 'static>(
    world: &World,
    name: &str,
    kind: &str,
) -> Result<Handle<T>, LoadError> {
    world
        .resource::<Assets<T>>()
        .find(name)
        .ok_or_else(|| format!("there is no {kind} named `{name}`"))
}

/// Images with names that begin like this are drawn by a camera of the scene.
pub const CAMERA_IMAGE: &str = "camera:";

/// The image that a camera with this name draws into, or will. None if the name is not
/// one of those.
pub fn camera_image(world: &mut World, name: &str) -> Option<Handle<Image>> {
    if !name.starts_with(CAMERA_IMAGE) {
        return None;
    }
    let mut images = world.resource_mut::<Assets<Image>>();
    let known = images.find(name);
    Some(known.unwrap_or_else(|| images.add_named(name, Image::empty(false))))
}

/// Makes a place for each image of a camera that is named in a component, because what
/// shows it can come before the camera.
pub(crate) fn expect_cameras(world: &mut World, component: &str) {
    for part in component.split('"').skip(1).step_by(2) {
        camera_image(world, part);
    }
}

pub(crate) fn register(registry: &mut Registry) {
    registry
        .hint("Camera.clear", Hint::Color)
        .hint("Camera.projection.fov_y", Hint::Angle)
        .hint("DirectionalLight.color", Hint::Color)
        .hint("PointLight.color", Hint::Color)
        .hint("SpotCone.angle", Hint::Angle)
        .hint("SpotCone.softness", Hint::Range(0.0, 1.0))
        .hint("Light2d.color", Hint::Color)
        .hint("Light2d.shadows", Hint::Range(0.0, 1.0))
        .hint("SnowTrail.depth", Hint::Range(0.0, 1.0))
        .hint("EdgeBlend.amount", Hint::Range(0.0, 1.0))
        .hint("MeshRenderer.mesh", Hint::Mesh)
        .hint("MeshRenderer.material", Hint::Material)
        .hint("LowPoly.mesh", Hint::Mesh)
        .hint("LowPoly.material", Hint::Material)
        .hint("Sprite.image", Hint::Image)
        .hint("Sprite.color", Hint::Color)
        .register::<Transform>("Transform")
        .register::<crate::Off>(crate::OFF)
        .register::<Camera>("Camera")
        .register::<DirectionalLight>("DirectionalLight")
        .register::<PointLight>("PointLight")
        .register::<SpotCone>("SpotCone")
        .register::<Light2d>("Light2d")
        .register::<Shadow2d>("Shadow2d")
        .register::<SpriteFoot>("SpriteFoot")
        .hint("Standing.lean", Hint::Range(0.0, 1.0))
        .register::<Standing>("Standing")
        .hint("SpriteViews.blend", Hint::Range(0.0, 1.0))
        .hint("SpriteViews.squeeze", Hint::Range(0.0, 1.0))
        .register::<SpriteViews>("SpriteViews")
        .register::<Presence>("Presence")
        .register::<SnowTrail>("SnowTrail")
        .register::<EdgeBlend>("EdgeBlend")
        .register::<ShaderValues>("ShaderValues")
        .register_as::<MeshRenderer, MeshRendererFile>(
            "MeshRenderer",
            |world, renderer| {
                Ok(MeshRendererFile {
                    mesh: name_of(world, renderer.mesh, "mesh")?,
                    material: name_of(world, renderer.material, "material")?,
                })
            },
            |world, file| {
                Ok(MeshRenderer {
                    mesh: find(world, &file.mesh, "mesh")?,
                    material: find(world, &file.material, "material")?,
                })
            },
        )
        .register_as::<LowPoly, LowPolyFile>(
            "LowPoly",
            |world, low_poly| {
                Ok(LowPolyFile {
                    mesh: name_of(world, low_poly.mesh, "mesh")?,
                    material: name_of(world, low_poly.material, "material")?,
                    distance: low_poly.distance,
                })
            },
            |world, file| {
                Ok(LowPoly {
                    mesh: find(world, &file.mesh, "mesh")?,
                    material: find(world, &file.material, "material")?,
                    distance: file.distance,
                })
            },
        )
        .register_as::<Sprite, SpriteFile>(
            "Sprite",
            |world, sprite| {
                Ok(SpriteFile {
                    image: sprite
                        .image
                        .map(|image| name_of(world, image, "image"))
                        .transpose()?,
                    size: sprite.size,
                    color: sprite.color,
                    region: sprite.region,
                    flip_x: sprite.flip_x,
                    flip_y: sprite.flip_y,
                    unlit: sprite.unlit,
                })
            },
            |world, file| {
                Ok(Sprite {
                    image: file
                        .image
                        .map(|name| find(world, &name, "image"))
                        .transpose()?,
                    size: file.size,
                    color: file.color,
                    region: file.region,
                    flip_x: file.flip_x,
                    flip_y: file.flip_y,
                    unlit: file.unlit,
                })
            },
        );
}
