use real_engine::prelude::*;
use serde::{Deserialize, Serialize};

/// A material as it is stored in a project, with the names of its textures.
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
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal_texture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_texture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emissive_texture: Option<String>,
    pub transparency: Transparency,
    pub double_sided: bool,
    pub unlit: bool,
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
        Self::describe(&material, &Assets::default())
    }

    pub fn describe(material: &Material, images: &Assets<Image>) -> Self {
        let name = |image: Option<Handle<Image>>| images.name(image?).map(String::from);
        Self {
            surface: material.surface,
            color: material.color,
            color2: material.color2,
            emissive: material.emissive,
            params: material.params,
            texture: name(material.texture),
            normal_texture: name(material.normal_texture),
            surface_texture: name(material.surface_texture),
            emissive_texture: name(material.emissive_texture),
            transparency: material.transparency,
            double_sided: material.double_sided,
            unlit: material.unlit,
        }
    }

    pub fn to_material(&self, images: &Assets<Image>) -> Material {
        let image = |name: &Option<String>| {
            let name = name.as_ref()?;
            let found = images.find(name);
            if found.is_none() {
                log::warn!("a material uses the image `{name}`, which does not exist");
            }
            found
        };
        Material {
            surface: self.surface,
            color: self.color,
            color2: self.color2,
            emissive: self.emissive,
            params: self.params,
            texture: image(&self.texture),
            normal_texture: image(&self.normal_texture),
            surface_texture: image(&self.surface_texture),
            emissive_texture: image(&self.emissive_texture),
            transparency: self.transparency,
            double_sided: self.double_sided,
            unlit: self.unlit,
        }
    }

    /// Names of the four `params`, in order. Empty ones are not used.
    pub fn param_names(surface: Surface) -> [&'static str; 4] {
        match surface {
            Surface::Lit => ["Metallic", "Roughness", "Bumps", "Shading"],
            Surface::Water => ["Wave height", "Wave speed", "Wave size", "Foam"],
            Surface::SnowIce => ["Snow", "Sparkle", "Cracks", "Texture scale"],
            Surface::Grass => ["Wind strength", "Wind speed", "Color variation", ""],
        }
    }
}
