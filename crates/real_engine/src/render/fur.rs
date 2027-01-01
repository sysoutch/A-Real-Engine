//! Fur on a material: hairs that stand out from the surface, drawn in layers.

use serde::{Deserialize, Serialize};

use super::{QualityLevel, Surface};
use crate::prelude::*;

/// Hairs on a [`Surface::Lit`] material. Any mesh can have them, without places for images:
/// they grow where the surface is.
///
/// They are drawn in layers over it, more of them the larger it is on the screen. That costs
/// a lot more than the surface alone, so it is for animals, hats and rugs, not for a whole
/// landscape. The low-poly look shows none.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fur {
    /// How long the longest hairs are, in meters. Zero for no fur.
    pub length: f32,
    /// How many hairs stand side by side along a centimeter.
    pub density: f32,
    /// How thick they are at their roots, from 0 to 1. They get thinner towards their tips.
    pub thickness: f32,
    /// Which way they are combed, in the space of the model, such as down and back. The
    /// longer it is, the flatter they lie, up to 1.
    pub lay: Vec3,
    /// How curly they are, from 0 to 1.
    pub curl: f32,
    /// How much they lean together in tufts, from 0 to 1.
    pub tufts: f32,
    /// How much wind moves them, from 0 to 1.
    pub wind: f32,
    /// How dark it is between them, from 0 to 1.
    pub shade: f32,
    /// How much light they mirror, from 0 to 1.
    pub shine: f32,
    /// For hair on heads: how long the hairs are that lie along the surface, in meters. They
    /// follow the image of the mesh downwards, whose places have to be in meters. Zero lets
    /// them stand up. `lay` and `curl` change nothing then.
    pub strands: f32,
    /// What their color is multiplied with at their tips. W is how much of that shows.
    pub tips: Vec4,
}

impl Default for Fur {
    fn default() -> Self {
        Self::NONE
    }
}

/// Below this many pixels, hairs cannot be told from the surface.
const SHORTEST: f32 = 1.5;
/// Fewer layers show gaps between them.
const FEWEST_LAYERS: f32 = 6.0;
/// Layers for every pixel that hairs are long.
const LAYERS_PER_PIXEL: f32 = 0.9;

impl Fur {
    pub const NONE: Self = Self {
        length: 0.0,
        density: 8.0,
        thickness: 0.7,
        lay: Vec3::new(0.0, -0.5, 0.0),
        curl: 0.0,
        tufts: 0.3,
        wind: 0.15,
        shade: 0.65,
        shine: 0.3,
        strands: 0.0,
        tips: Vec4::new(1.0, 1.0, 1.0, 0.0),
    };

    /// Usual fur with hairs of this length in meters.
    pub fn new(length: f32) -> Self {
        Self {
            length,
            ..Self::NONE
        }
    }

    pub fn is_there(&self) -> bool {
        self.length > 0.0
    }

    /// What `shaders/surfaces/fur.wgsl` reads.
    pub(super) fn numbers(&self, has_image: bool) -> [Vec4; 4] {
        let share = |part: f32| part.clamp(0.0, 1.0);
        [
            Vec4::new(
                self.length.max(0.0),
                self.density.clamp(0.1, 100.0) * 100.0,
                share(self.thickness),
                share(self.curl),
            ),
            self.lay.extend(share(self.wind)),
            Vec4::new(
                share(self.shade),
                share(self.tufts),
                share(self.shine),
                share(self.tips.w),
            ),
            self.tips.truncate().extend(f32::from(u8::from(has_image))),
        ]
    }

    /// How many layers show hairs that are this many pixels long.
    pub(super) fn layers(pixels: f32, level: QualityLevel, aside: bool) -> u32 {
        if pixels.is_nan() || pixels < SHORTEST {
            return 0;
        }
        let most = match level {
            QualityLevel::Lowest => 8.0,
            QualityLevel::Low => 12.0,
            QualityLevel::Medium => 20.0,
            QualityLevel::High => 32.0,
            _ => 48.0,
        };
        // Nobody looks closely at a mirror image.
        let most: f32 = if aside { most * 0.5 } else { most };
        (pixels * LAYERS_PER_PIXEL).clamp(FEWEST_LAYERS.min(most), most) as u32
    }
}

impl Material {
    /// Lets hairs grow out of it, see [`Fur`].
    pub fn with_fur(mut self, fur: Fur) -> Self {
        self.fur = fur;
        self
    }

    /// Whether hairs are drawn on it. Not on what has holes, can be seen through or is drawn by
    /// a shader of its own.
    pub(super) fn has_fur(&self) -> bool {
        self.fur.is_there()
            && self.surface == Surface::Lit
            && self.transparency == Transparency::None
            && !(self.unlit || self.on_top || self.is_cut())
            && self.views.is_none()
            && self.shader.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fur_gets_fewer_layers_from_afar_and_none_where_it_cannot_be_seen() {
        let layers = |pixels| Fur::layers(pixels, QualityLevel::High, false);
        assert_eq!(layers(0.5), 0);
        assert!(layers(5.0) < layers(20.0));
        assert_eq!(layers(500.0), layers(5000.0));
        assert!(Fur::layers(500.0, QualityLevel::Low, false) < layers(500.0));
        assert!(Fur::layers(500.0, QualityLevel::High, true) < layers(500.0));
    }

    #[test]
    fn only_solid_things_have_fur() {
        let mut material = Material::lit(Vec4::ONE);
        assert!(!material.has_fur());
        material = material.with_fur(Fur::new(0.03));
        assert!(material.has_fur());
        material.transparency = Transparency::Blend;
        assert!(!material.has_fur());
    }
}
