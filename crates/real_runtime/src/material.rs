use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// A material as it is stored in a project, with the texture's name.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MaterialFile {
    pub surface: Surface,
    pub color: Vec4,
    pub color2: Vec4,
    pub emissive: Vec3,
    pub params: Vec4,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
}

impl Default for MaterialFile {
    fn default() -> Self {
        Self::with_surface(Surface::Lit)
    }
}

impl MaterialFile {
    /// The usual look of a surface.
    pub fn with_surface(surface: Surface) -> Self {
        let material = match surface {
            Surface::Lit => Material::lit(srgb(0.8, 0.8, 0.8)),
            Surface::Water => Material::water(),
            Surface::SnowIce => Material::snow_ice(),
            Surface::Grass => Material::grass(),
        };
        Self {
            surface: material.surface,
            color: material.color,
            color2: material.color2,
            emissive: material.emissive,
            params: material.params,
            texture: None,
        }
    }

    pub fn to_material(&self, images: &Assets<Image>) -> Material {
        let texture = self.texture.as_ref().and_then(|name| {
            let found = images.find(name);
            if found.is_none() {
                log::warn!("a material uses the image `{name}`, which does not exist");
            }
            found
        });
        Material {
            surface: self.surface,
            color: self.color,
            color2: self.color2,
            emissive: self.emissive,
            params: self.params,
            texture,
        }
    }

    /// Names of the four `params`, in order. Empty ones are not used.
    pub fn param_names(surface: Surface) -> [&'static str; 4] {
        match surface {
            Surface::Lit => ["Metallic", "Roughness", "", ""],
            Surface::Water => ["Wave height", "Wave speed", "Wave size", "Foam"],
            Surface::SnowIce => ["Snow", "Sparkle", "Cracks", "Texture scale"],
            Surface::Grass => ["Wind strength", "Wind speed", "Color variation", ""],
        }
    }
}
