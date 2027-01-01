use std::collections::BTreeMap;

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
    pub extra: Vec4,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub normal_texture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub surface_texture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub emissive_texture: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub height_texture: Option<String>,
    /// How often the images are repeated across and down.
    #[serde(skip_serializing_if = "is_once")]
    pub repeat: Vec2,
    /// A shader file of the project. Only for [`Surface::Lit`] and
    /// [`Surface::Toon`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shader: Option<String>,
    /// What it says about the values and images of its shader file. It keeps
    /// those that the file does not have, which may be about to come back.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub values: BTreeMap<String, ShaderValue>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub images: BTreeMap<String, String>,
    pub transparency: Transparency,
    pub double_sided: bool,
    pub unlit: bool,
    /// Shown even where something is in front of it.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub on_top: bool,
    /// A line around the object: color and width.
    #[serde(skip_serializing_if = "no_outline")]
    pub outline: Vec4,
    /// How much light shines along fine strands.
    #[serde(skip_serializing_if = "is_zero")]
    pub anisotropy: f32,
    /// Hairs that stand out from it.
    #[serde(skip_serializing_if = "no_fur")]
    pub fur: Fur,
    /// How long they are at each place, from black for none to white.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fur_texture: Option<String>,
}

fn is_zero(number: &f32) -> bool {
    *number == 0.0
}

fn no_fur(fur: &Fur) -> bool {
    !fur.is_there()
}

fn is_once(repeat: &Vec2) -> bool {
    *repeat == Vec2::ONE
}

fn no_outline(outline: &Vec4) -> bool {
    outline.w <= 0.0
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
            // Things only melt while a game runs, nobody picks this.
            Surface::Lit | Surface::Melt => Material::lit(srgb(0.8, 0.8, 0.8)),
            Surface::Water => Material::water(),
            Surface::SnowIce => Material::snow_ice(),
            Surface::Grass => Material::grass(),
            Surface::Ground => Material::ground(),
            Surface::Toon => Material::toon(srgb(0.8, 0.8, 0.8)),
            Surface::Terrain => Material::terrain(),
            Surface::Rock => Material::rock(),
        };
        Self::describe(&material, &Assets::default(), &Assets::default())
    }

    pub fn describe(material: &Material, images: &Assets<Image>, shaders: &Assets<Shader>) -> Self {
        let of_shader = material.images.iter();
        let of_shader =
            of_shader.filter_map(|(slot, image)| Some((slot.clone(), images.name(*image)?.into())));
        let name = |image: Option<Handle<Image>>| images.name(image?).map(String::from);
        Self {
            surface: material.surface,
            color: material.color,
            color2: material.color2,
            emissive: material.emissive,
            params: material.params,
            extra: material.extra,
            texture: name(material.texture),
            normal_texture: name(material.normal_texture),
            surface_texture: name(material.surface_texture),
            emissive_texture: name(material.emissive_texture),
            height_texture: name(material.height_texture),
            repeat: material.uv.truncate().truncate(),
            shader: material
                .shader
                .and_then(|shader| shaders.name(shader))
                .map(String::from),
            values: material.values.clone(),
            images: of_shader.collect(),
            transparency: material.transparency,
            double_sided: material.double_sided,
            unlit: material.unlit,
            on_top: material.on_top,
            outline: material.outline,
            anisotropy: material.anisotropy,
            fur: material.fur,
            fur_texture: name(material.fur_texture),
        }
    }

    /// Also makes a place for a shader file that is not there yet, so that the
    /// material shows it as soon as it is.
    pub fn to_material(&self, world: &mut World) -> Material {
        let shader = self.shader.as_ref().map(|name| {
            let mut shaders = world.resource_mut::<Assets<Shader>>();
            shaders.find(name).unwrap_or_else(|| {
                log::error!("a material uses the shader `{name}`, which does not exist");
                shaders.add_named(name, Shader::missing(name))
            })
        });
        let named = [
            &self.texture,
            &self.normal_texture,
            &self.surface_texture,
            &self.emissive_texture,
            &self.height_texture,
            &self.fur_texture,
        ];
        let named = named.into_iter().flatten().chain(self.images.values());
        for name in named {
            real_scene::camera_image(world, name);
        }
        let images = world.resource::<Assets<Image>>();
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
            extra: self.extra,
            texture: image(&self.texture),
            normal_texture: image(&self.normal_texture),
            surface_texture: image(&self.surface_texture),
            emissive_texture: image(&self.emissive_texture),
            uv: Vec4::new(self.repeat.x, self.repeat.y, 0.0, 0.0),
            uv_slant: Vec2::ZERO,
            bump_scale: Vec2::ONE,
            anisotropy: self.anisotropy,
            on_top: self.on_top,
            cuts: Vec::new(),
            depth_offset: Vec2::ZERO,
            stencil: None,
            views: None,
            height_texture: image(&self.height_texture),
            shader,
            values: self.values.clone(),
            numbers: Vec::new(),
            adds: false,
            no_fog: false,
            covers: false,
            plain_shadow: false,
            no_shadows: false,
            images: self
                .images
                .iter()
                .filter_map(|(slot, name)| Some((slot.clone(), image(&Some(name.clone()))?)))
                .collect(),
            transparency: self.transparency,
            double_sided: self.double_sided,
            unlit: self.unlit,
            tone_mapped: false,
            outline: self.outline,
            fur: self.fur,
            fur_texture: image(&self.fur_texture),
        }
    }

    /// Names of the four `params`, in order. Empty ones are not used.
    pub fn param_names(surface: Surface) -> [&'static str; 4] {
        match surface {
            Surface::Rock => ["", "Roughness", "Bumps", "Detail size"],
            Surface::Lit | Surface::Melt => [
                "Metallic",
                "Roughness",
                "Normal strength",
                "Occlusion strength",
            ],
            Surface::Water => ["Wave height", "Wave speed", "Wave size", "Foam"],
            Surface::SnowIce => ["Snow", "Sparkle", "Cracks", "Texture scale"],
            Surface::Grass => [
                "Wind strength",
                "Wind speed",
                "Color variation",
                "Color from ground",
            ],
            Surface::Ground => ["Detail size", "Bumps", "Pebbles", "Bare patches"],
            Surface::Toon => ["Steps", "Softness", "Highlight", "Rim light"],
            Surface::Terrain => ["Detail size", "Bumps", "Sand below", "Steepest grass"],
        }
    }

    /// Names of the four numbers in `extra`, with the highest value that makes
    /// sense for each. Empty ones are not used.
    pub fn extra_names(surface: Surface) -> [(&'static str, f32); 4] {
        match surface {
            // The second is the kind of pattern, not an amount.
            Surface::Toon => [
                ("Amount of shade", 1.0),
                ("", 0.0),
                ("Pattern size", 4.0),
                ("", 0.0),
            ],
            Surface::Lit | Surface::Rock | Surface::Melt => {
                [("Reflection", 1.0), ("", 0.0), ("", 0.0), ("", 0.0)]
            }
            // The other two are the kinds of path edge and road, not amounts.
            Surface::Ground => [("Puddles", 1.0), ("", 0.0), ("Edge width", 1.0), ("", 0.0)],
            Surface::Water => [
                ("Shore foam", 3.0),
                ("Clarity", 20.0),
                ("Caustics", 3.0),
                ("Rings", 3.0),
            ],
            // The first three are the color of earth.
            Surface::Terrain => [("", 0.0), ("", 0.0), ("", 0.0), ("Rock layers", 1.5)],
            Surface::SnowIce => [("Trail depth", 3.0), ("", 0.0), ("", 0.0), ("", 0.0)],
            Surface::Grass => [
                ("Hue variation", 2.0),
                ("Bending", 3.0),
                ("Ground image width", 500.0),
                ("Flowers", 1.0),
            ],
        }
    }

    /// Whether the surface uses the color image, and what it is for.
    pub fn texture_use(surface: Surface) -> Option<&'static str> {
        match surface {
            Surface::Lit | Surface::Toon | Surface::Melt => {
                Some("The color, multiplied with the one above")
            }
            Surface::Grass => Some(
                "A picture of the ground seen from above. The grass takes its colors from it",
            ),
            Surface::Ground => Some(
                "The color of the ground. Green and yellow places get turf, brown and gray ones bare earth",
            ),
            Surface::Water | Surface::SnowIce | Surface::Terrain | Surface::Rock => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_cartoon_keeps_its_outline_and_old_files_have_none() {
        let toon = MaterialFile::with_surface(Surface::Toon);
        assert!(toon.outline.w > 0.0);
        let text = ron::to_string(&toon).unwrap();
        assert_eq!(ron::from_str::<MaterialFile>(&text).unwrap(), toon);

        let old: MaterialFile = ron::from_str("(surface: Lit)").unwrap();
        assert_eq!(old.outline.w, 0.0);
        assert!(!ron::to_string(&old).unwrap().contains("outline"));
    }
}
