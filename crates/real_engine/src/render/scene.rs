//! Components and assets that describe what to draw.

use std::collections::BTreeMap;

use bevy_ecs::prelude::*;
use glam::camera::rh::proj::directx::{orthographic, perspective};
use glam::{IVec2, Mat2, Mat4, Vec2, Vec3, Vec4};

use serde::{Deserialize, Serialize};

use super::fur::Fur;
use super::{Mesh, Shader, ShaderValue, Stencil};
use crate::assets::{Assets, Handle};
use crate::transform::Transform;

/// Converts a color as picked in an image editor to the linear values used for
/// lighting.
pub fn srgb(r: f32, g: f32, b: f32) -> Vec4 {
    let linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    Vec4::new(linear(r), linear(g), linear(b), 1.0)
}

#[derive(Debug, Clone)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    /// sRGB pixels, four bytes each, top row first.
    pub rgba: Vec<u8>,
    /// Keep hard pixel edges, for pixel art.
    pub nearest: bool,
}

impl Image {
    /// Stands for an image that is not loaded yet. What uses it is not shown.
    pub fn empty(nearest: bool) -> Self {
        Self {
            width: 0,
            height: 0,
            rgba: Vec::new(),
            nearest,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.width == 0 || self.height == 0
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, image::ImageError> {
        let decoded = image::load_from_memory(bytes)?.into_rgba8();
        Ok(Self {
            width: decoded.width(),
            height: decoded.height(),
            rgba: decoded.into_raw(),
            nearest: false,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Projection {
    Perspective {
        #[serde(default = "defaults::fov_y")]
        fov_y: f32,
        #[serde(default = "defaults::near")]
        near: f32,
        #[serde(default = "defaults::far")]
        far: f32,
    },
    /// `height` is how many world units fit vertically.
    Orthographic {
        #[serde(default = "defaults::height")]
        height: f32,
        #[serde(default = "defaults::near_2d")]
        near: f32,
        #[serde(default = "defaults::far_2d")]
        far: f32,
    },
}

mod defaults {
    pub fn fov_y() -> f32 {
        60f32.to_radians()
    }
    pub fn near() -> f32 {
        0.1
    }
    pub fn far() -> f32 {
        500.0
    }
    pub fn height() -> f32 {
        10.0
    }
    pub fn near_2d() -> f32 {
        -1000.0
    }
    pub fn far_2d() -> f32 {
        1000.0
    }
}

#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Camera {
    pub projection: Projection,
    /// Cameras with a higher order draw on top of lower ones.
    pub order: i32,
    /// Background color, or `None` to draw over what is already there.
    pub clear: Option<Vec4>,
    /// Draw the environment's sky instead of the clear color.
    pub sky: bool,
    /// Shows only what is above this plane of the world, such as what lies behind a
    /// portal. The camera has to be below it. Effects that need the depth of the
    /// scene are left out then. For the numbers see [`Material::cuts`].
    #[serde(skip)]
    pub near_plane: Option<Vec4>,
    /// Draws at the size of the window, whatever the resolution of the picture is, so that
    /// an interface stays sharp. So do all cameras that come after it. Only for cameras
    /// without a background that lie over others.
    #[serde(skip)]
    pub on_window: bool,
    /// For pixel art, how many of its pixels are a meter. An orthographic camera then draws
    /// one pixel for each of them and enlarges the picture by a whole number, so that all
    /// pixels are equally large in any window. `height` is met as closely as that allows.
    /// 0 draws as usual.
    pub pixels_per_meter: f32,
}

/// How a picture in pixel art comes to the window, see [`Camera::pixels_per_meter`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PixelGrid {
    /// How many pixels of the window are one of the picture, across and down.
    pub times: u32,
    /// How large the picture is drawn. A little more than the window shows.
    pub size: (u32, u32),
    /// Where its upper left corner is in the window. This is how the world moves on evenly,
    /// although the picture itself only moves by whole pixels of its own.
    pub corner: IVec2,
}

impl PixelGrid {
    /// `place` is where the camera is, and `on` as in [`shows_pixels`].
    pub fn new(camera: &Camera, place: Vec2, window: (u32, u32), on: bool) -> Option<Self> {
        let times = camera.enlarged(window.1, on)?;
        // One more on each side, and an even number, so that its middle is between two.
        let more = |pixels: u32| (pixels.div_ceil(times) + 2).next_multiple_of(2);
        let size = (more(window.0), more(window.1));
        let apart = (place * camera.pixels_per_meter - camera.on_pixel(place)) * times as f32;
        let apart = apart.round().as_ivec2();
        let left = |window: u32, size: u32| (window as i32 - (size * times) as i32).div_euclid(2);
        Some(Self {
            times,
            size,
            corner: IVec2::new(
                left(window.0, size.0) - apart.x,
                left(window.1, size.1) + apart.y,
            ),
        })
    }
}

/// Whether pictures in pixel art are shown now: always, or in a game with two looks while
/// that one is chosen.
pub(crate) fn shows_pixels(world: &World) -> bool {
    let both = world.get_resource::<PixelImages>();
    both.is_none_or(|both| both.0.is_empty())
        || world.get_resource::<ArtStyle>() == Some(&ArtStyle::PixelArt)
}

impl Default for Camera {
    fn default() -> Self {
        Self::perspective()
    }
}

impl Camera {
    pub fn perspective() -> Self {
        Self {
            projection: Projection::Perspective {
                fov_y: defaults::fov_y(),
                near: defaults::near(),
                far: defaults::far(),
            },
            order: 0,
            clear: Some(Vec4::new(0.0, 0.0, 0.0, 1.0)),
            sky: true,
            near_plane: None,
            on_window: false,
            pixels_per_meter: 0.0,
        }
    }

    pub fn orthographic(height: f32) -> Self {
        Self {
            projection: Projection::Orthographic {
                height,
                near: defaults::near_2d(),
                far: defaults::far_2d(),
            },
            order: 0,
            clear: Some(srgb(0.1, 0.11, 0.14)),
            sky: false,
            near_plane: None,
            on_window: false,
            pixels_per_meter: 0.0,
        }
    }

    /// How many pixels of a window of this height show one of pixel art.
    fn enlarged(&self, window: u32, on: bool) -> Option<u32> {
        let Projection::Orthographic { height, .. } = self.projection else {
            return None;
        };
        let pixels = height * self.pixels_per_meter;
        (on && pixels > 0.0 && pixels.is_finite() && window > 0)
            .then(|| (window as f32 / pixels).round().max(1.0) as u32)
    }

    /// The closest place between pixels of the art, counted in them.
    fn on_pixel(&self, place: Vec2) -> Vec2 {
        (place * self.pixels_per_meter).round()
    }

    /// What it really shows in a window of this size. With [`Self::pixels_per_meter`] that is
    /// a little more or less than it was told, so whoever wants to know what lies under the
    /// mouse has to ask this one.
    pub fn in_window(self, world: &World, window: (u32, u32)) -> Self {
        match self.enlarged(window.1, shows_pixels(world)) {
            Some(times) => self.with_height(window.1 as f32 / times as f32 / self.pixels_per_meter),
            None => self,
        }
    }

    /// The same camera for the picture of a [`PixelGrid`], and where it is.
    pub(crate) fn on_grid(self, grid: &PixelGrid, mut place: Mat4) -> (Self, Mat4) {
        let middle = place.w_axis;
        let at = self.on_pixel(middle.truncate().truncate()) / self.pixels_per_meter;
        place.w_axis = at.extend(middle.z).extend(1.0);
        let height = grid.size.1 as f32 / self.pixels_per_meter;
        (self.with_height(height), place)
    }

    fn with_height(mut self, new: f32) -> Self {
        if let Projection::Orthographic { height, .. } = &mut self.projection {
            *height = new;
        }
        self
    }

    /// From the world to the picture, for a camera at `place`. With a
    /// [`Self::near_plane`], that is where the picture begins.
    pub(super) fn sight(&self, aspect: f32, place: Mat4) -> Mat4 {
        let plain = self.matrix(aspect) * place.inverse();
        let Some(plane) = self.near_plane else {
            return plain;
        };
        // The farthest corner of the picture stays the farthest.
        let seen = place.transpose() * plane;
        let corner = Vec4::new(seen.x.signum(), seen.y.signum(), 1.0, 1.0);
        let reach = plane.dot(plain.inverse() * corner);
        if reach <= 0.0 {
            return plain;
        }
        let mut rows = plain.transpose();
        rows.z_axis = plane / reach;
        rows.transpose()
    }

    pub fn matrix(&self, aspect: f32) -> Mat4 {
        match self.projection {
            Projection::Perspective { fov_y, near, far } => perspective(fov_y, aspect, near, far),
            Projection::Orthographic { height, near, far } => {
                let y = height * 0.5;
                let x = y * aspect;
                orthographic(-x, x, -y, y, near, far)
            }
        }
    }
}

/// Which shader a material uses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Surface {
    /// Physically based. `params` is metallic, roughness, and how strong the
    /// normal texture and the shading in the surface texture are. Smooth ones
    /// mirror what is on the screen, and `extra` starts with how much more
    /// than their material would, and goes on with how much light comes
    /// through from behind, as with curtains and leaves.
    Lit,
    /// `params` is wave height, wave speed, wave size, foam amount. `extra`
    /// is the width of the foam along the shore, how far one sees into the
    /// water, the strength of the light pattern on the ground below, and the
    /// strength of rings around a [`Presence`].
    Water,
    /// `params` is snow coverage, sparkle, crack amount, texture scale. `extra`
    /// is how deep trails look.
    SnowIce,
    /// `params` is wind strength, wind speed, color variation, and how much
    /// color comes from the ground image in `texture`. `extra` is hue
    /// variation, how far blades bend away from a [`Presence`], and the width
    /// of the square that the ground image covers around the object.
    Grass,
    /// Soil with fine detail drawn on it: turf where the color is greenish or
    /// yellowish, and bare earth with pebbles and cracks where it is brown or
    /// gray. `params` is the size of the detail, how bumpy it is, the amount
    /// of pebbles, and the amount of bare patches when there is no `texture`
    /// to say where they are. `extra` is the amount of puddles, what is
    /// painted along the border of turf and earth, how wide that is, and what
    /// the road is made of, see [`Material::with_road`] and
    /// [`Material::with_path_edge`]. For `emissive` see
    /// [`Material::with_path`].
    Ground,
    /// Drawn like a cartoon. `color2` is what the color is multiplied with in
    /// the shade. `params` is the number of steps from light to shade, how
    /// soft they are, the size of the highlight, and the light around the
    /// rim. `extra` is how much lies in the shade, what the shade is drawn
    /// with, see [`Material::with_shade_pattern`], and how large that is.
    Toon,
    /// Ground made of volume, from the crate `real_terrain`: grass in `color`,
    /// rock in `color2`, sand in `emissive` and earth in the first three
    /// numbers of `extra`. The fourth is how much the layers of the rock
    /// differ. `params` is the size of the detail, how bumpy it is, the height
    /// in the world below which there is sand, and how steep grass can stand:
    /// walls are what faces up less than this, from 0 to 1.
    ///
    /// `normal_texture`, `surface_texture` and `height_texture` can replace the
    /// images of rock, sand and turf. They hold the direction of bumps in red
    /// and green, the height in blue, and the brightness in alpha, from half to
    /// full.
    Terrain,
    /// Broken stone in `color` for things of any shape: the engine lays it on
    /// from three sides, so the mesh needs no `uv`. It moves along with the
    /// thing. `params.y` is the roughness, `params.z` how bumpy it is, and
    /// `params.w` the size of the detail.
    Rock,
    /// A [`Surface::Lit`] that heat changes, from the crate `real_melt`, which
    /// makes it from the material of a thing when that is hit, see
    /// [`Material::melting`]. Its meshes bring [`Mesh::heat`].
    Melt,
}

impl Surface {
    /// Whether materials with it can have a shader file, see
    /// [`Material::shader`].
    pub fn takes_shader(self) -> bool {
        matches!(self, Self::Lit | Self::Toon)
    }
}

/// What draws the shade of a [`Surface::Toon`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShadePattern {
    /// Plain color, in steps.
    #[default]
    Plain,
    /// Dots that grow as it gets darker, as in printed comics.
    Dots,
    Lines,
    /// Lines, and more lines across them where it is darkest.
    Hatching,
}

impl ShadePattern {
    pub const ALL: [Self; 4] = [Self::Plain, Self::Dots, Self::Lines, Self::Hatching];

    /// What stands for it in the numbers of a material. Also in `shaders`.
    pub fn number(self) -> f32 {
        self as u32 as f32
    }

    pub fn from_number(number: f32) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|pattern| pattern.number() == number)
    }
}

/// How a [`Surface::Lit`] material uses the alpha of its color and texture.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub enum Transparency {
    /// Not at all.
    #[default]
    None,
    /// Holes where alpha is below this limit, for leaves and fences.
    Cutout(f32),
    /// See-through, for glass. Casts no shadow without [`FullShadow`].
    Blend,
}

/// What a path on a [`Surface::Ground`] is made of, see
/// [`Material::with_road`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Road {
    #[default]
    Earth,
    Concrete,
    Asphalt,
    Cobblestones,
    Gravel,
    Sand,
    Snow,
    Ice,
}

impl Road {
    pub const ALL: [Self; 8] = [
        Self::Earth,
        Self::Concrete,
        Self::Asphalt,
        Self::Cobblestones,
        Self::Gravel,
        Self::Sand,
        Self::Snow,
        Self::Ice,
    ];

    /// What stands for it in the numbers of a material. Also in `shaders`.
    pub fn number(self) -> f32 {
        self as u32 as f32
    }

    pub fn from_number(number: f32) -> Option<Self> {
        Self::ALL.into_iter().find(|road| road.number() == number)
    }
}

/// What [`Material::over_ground`] leaves in place of the swaying.
pub(super) const OVER_GROUND: f32 = -1.0;

#[derive(Debug, Clone)]
pub struct Material {
    pub surface: Surface,
    pub color: Vec4,
    /// Deep water, ice, grass-root or bare-earth color, depending on the surface.
    pub color2: Vec4,
    pub emissive: Vec3,
    pub params: Vec4,
    /// More numbers. What they mean depends on the surface.
    pub extra: Vec4,
    /// Multiplied with `color`. For grass, the picture of the ground below it.
    /// The other textures are only for [`Surface::Lit`].
    pub texture: Option<Handle<Image>>,
    /// Small bumps, as directions with green pointing up.
    pub normal_texture: Option<Handle<Image>>,
    /// Shading in red, roughness in green, metal in blue.
    pub surface_texture: Option<Handle<Image>>,
    /// Multiplied with `emissive`.
    pub emissive_texture: Option<Handle<Image>>,
    /// Heights, where white is high, for [`Surface::Lit`]. `extra.y` is how
    /// deep black lies below the surface, in meters. Bumps come from it too
    /// when there is no `normal_texture`.
    pub height_texture: Option<Handle<Image>>,
    pub transparency: Transparency,
    /// Also show the back of triangles.
    pub double_sided: bool,
    /// Show the plain color, without light, shadow or fog.
    pub unlit: bool,
    /// With `unlit`: the color is light, which tone mapping makes paler like that of lit
    /// things. Else the screen shows it exactly as it is.
    pub tone_mapped: bool,
    /// A line around the object: its color, and its width in pixels of a
    /// picture that is 1080 high. Zero wide for none. Only for solid materials
    /// of [`Surface::Lit`], [`Surface::Toon`] and [`Surface::SnowIce`].
    pub outline: Vec4,
    /// A piece of the project's own shader code. Only for [`Surface::Lit`]
    /// and [`Surface::Toon`], and without `height_texture`.
    pub shader: Option<Handle<Shader>>,
    /// Values and images of that shader, by the names in its file. What is not
    /// here is as the file says.
    pub values: BTreeMap<String, ShaderValue>,
    pub images: BTreeMap<String, Handle<Image>>,
    /// What a [`ShaderProgram`](super::ShaderProgram) reads, in its own order.
    pub numbers: Vec<Vec4>,
    /// See-through things add their light to what is behind them, instead of
    /// covering it. Only for [`Surface::Lit`].
    pub adds: bool,
    /// With `unlit`: fog between it and the camera changes nothing.
    pub no_fog: bool,
    /// See-through things hide what is drawn after them and lies behind them,
    /// also their own back. Others show all their sides through each other.
    pub covers: bool,
    /// Its shadow is that of the shape without its own shader, whatever that
    /// moves or cuts away.
    pub plain_shadow: bool,
    /// No shadow falls on it, not even its own.
    pub no_shadows: bool,
    /// How often its images repeat across and down, and how far they are
    /// moved, as shares of their size.
    pub uv: Vec4,
    /// What turns and slants its images: how much of the place across counts
    /// for down, and the other way around. See [`Self::turn_images`].
    pub uv_slant: Vec2,
    /// How strong the bumps of `normal_texture` are across and down, multiplied with
    /// `params.z`. With -1 for down, green points down in the image instead of up.
    pub bump_scale: Vec2,
    /// How much light shines along fine strands, as on hair, silk and brushed metal (anisotropic
    /// highlights), from 0 to 1. The strands go down the image. For [`Surface::Lit`].
    pub anisotropy: f32,
    /// Drawn over everything else, even what is in front of it. For
    /// [`Surface::Lit`] and [`Surface::Toon`].
    pub on_top: bool,
    /// Planes that cut it, for [`Surface::Lit`] and [`Surface::Toon`]: what is below
    /// one of them is left out, such as the drink above its level in a glass. X, Y and
    /// Z are the direction of a plane in the world, and W is how far the world's
    /// middle is above it. The first [`Material::MOST_CUTS`] count.
    pub cuts: Vec<Vec4>,
    /// Pulls it nearer to the camera when both lie in the same place, such as a mark on
    /// a wall: by its slope, and by the smallest steps of depth. Below zero is nearer.
    pub depth_offset: Vec2,
    /// What it does with the stencil buffer. For [`Surface::Lit`] and [`Surface::Toon`].
    pub stencil: Option<Stencil>,
    /// The image has pictures from all around, see [`SpriteViews`](super::SpriteViews).
    /// The engine makes such materials itself.
    pub views: Option<[Vec4; 4]>,
    /// Hairs that stand out from it. Only for solid materials of [`Surface::Lit`].
    pub fur: Fur,
    /// How long they are at each place: white for all of [`Fur::length`], black for none.
    /// It takes the place of `height_texture`, and needs a material without `shader`.
    pub fur_texture: Option<Handle<Image>>,
}

/// Surfaces rougher than this mirror nothing. Also in `shaders/reflections.wgsl`.
pub(super) const MIRROR_ROUGHEST: f32 = 0.45;

impl Material {
    /// Whether it shows mirror images of other things, and so must be drawn
    /// after them.
    pub(super) fn mirrors(&self) -> bool {
        match self.surface {
            Surface::Lit | Surface::Rock | Surface::Melt => {
                !self.unlit && self.params.y < MIRROR_ROUGHEST
            }
            Surface::Ground => self.extra.x > 0.0,
            Surface::Water => true,
            Surface::SnowIce | Surface::Grass | Surface::Toon | Surface::Terrain => false,
        }
    }

    /// Whether a line is drawn around it.
    pub(super) fn has_outline(&self) -> bool {
        let solid = matches!(
            self.surface,
            Surface::Lit | Surface::Toon | Surface::SnowIce | Surface::Rock | Surface::Melt
        );
        let whole = self.transparency == Transparency::None && !self.is_cut();
        solid && self.outline.w > 0.0 && whole
    }

    /// Drawn like a cartoon: a light color, a colored shade with a crisp edge,
    /// a highlight, a bright rim and an outline.
    pub fn toon(color: Vec4) -> Self {
        Self {
            surface: Surface::Toon,
            color2: Vec4::new(0.40, 0.38, 0.78, 0.0),
            params: Vec4::new(2.0, 0.0, 0.35, 0.3),
            extra: Vec4::new(0.5, 0.0, 1.0, 0.0),
            outline: Vec4::new(0.016, 0.01, 0.03, 3.0),
            ..Self::lit(color)
        }
    }

    /// How many steps a [`Surface::Toon`] has from light to shade, from 2 to
    /// 6, and how soft they are: 0 for crisp ones, 1 for a smooth ramp.
    pub fn with_steps(mut self, steps: u32, softness: f32) -> Self {
        self.params.x = steps as f32;
        self.params.y = softness;
        self
    }

    /// What the color of a [`Surface::Toon`] is multiplied with in the shade.
    pub fn with_shade(mut self, tint: Vec3) -> Self {
        self.color2 = tint.extend(self.color2.w);
        self
    }

    /// Draws the shade of a [`Surface::Toon`] with dots or lines. A `size` of 1
    /// is usual.
    pub fn with_shade_pattern(mut self, pattern: ShadePattern, size: f32) -> Self {
        self.extra.y = pattern.number();
        self.extra.z = size;
        self
    }

    /// Draws a line around the object, see [`Material::outline`].
    pub fn with_outline(mut self, color: Vec3, width: f32) -> Self {
        self.outline = color.extend(width);
        self
    }

    pub fn lit(color: Vec4) -> Self {
        Self {
            surface: Surface::Lit,
            color,
            color2: Vec4::ZERO,
            emissive: Vec3::ZERO,
            params: Vec4::new(0.0, 0.7, 1.0, 1.0),
            extra: Vec4::ZERO,
            texture: None,
            normal_texture: None,
            surface_texture: None,
            emissive_texture: None,
            height_texture: None,
            transparency: Transparency::None,
            double_sided: false,
            unlit: false,
            tone_mapped: false,
            outline: Vec4::ZERO,
            shader: None,
            values: BTreeMap::new(),
            images: BTreeMap::new(),
            numbers: Vec::new(),
            adds: false,
            no_fog: false,
            covers: false,
            plain_shadow: false,
            no_shadows: false,
            uv: Vec4::new(1.0, 1.0, 0.0, 0.0),
            uv_slant: Vec2::ZERO,
            bump_scale: Vec2::ONE,
            anisotropy: 0.0,
            on_top: false,
            cuts: Vec::new(),
            depth_offset: Vec2::ZERO,
            stencil: None,
            views: None,
            fur: Fur::NONE,
            fur_texture: None,
        }
    }

    /// How many planes can cut a material.
    pub const MOST_CUTS: usize = 4;

    /// Whether planes cut it.
    pub(super) fn is_cut(&self) -> bool {
        matches!(self.surface, Surface::Lit | Surface::Toon) && !self.cuts.is_empty()
    }

    /// Turns its images around their middle, counterclockwise, in radians.
    pub fn turn_images(&mut self, angle: f32) {
        let turn = Mat2::from_angle(-angle);
        let across = turn * Vec2::new(self.uv.x, self.uv_slant.y);
        let down = turn * Vec2::new(self.uv_slant.x, self.uv.y);
        let at = turn * (Vec2::new(self.uv.z, self.uv.w) - 0.5) + 0.5;
        self.uv = Vec4::new(across.x, down.y, at.x, at.y);
        self.uv_slant = Vec2::new(down.x, across.y);
    }

    pub fn metallic_roughness(mut self, metallic: f32, roughness: f32) -> Self {
        self.params.x = metallic;
        self.params.y = roughness;
        self
    }

    /// Lets a [`Surface::Lit`] material with [`Transparency::Cutout`] sway in
    /// the wind, such as the crown of a tree: `meters` is how far it goes four
    /// meters above its object. The object itself stays where it is.
    pub fn with_sway(mut self, meters: f32) -> Self {
        // The other surfaces have their second color there.
        self.color2.w = meters;
        self
    }

    /// For what lies on ground that shows fewer triangles from afar, such as a
    /// path: it stays in front of it at any distance.
    pub fn over_ground(mut self) -> Self {
        self.color2.w = OVER_GROUND;
        self
    }

    /// Use with a finely divided [`Mesh::plane`], which the waves bend.
    pub fn water() -> Self {
        Self {
            surface: Surface::Water,
            color: srgb(0.16, 0.62, 0.66),
            color2: srgb(0.02, 0.16, 0.30),
            params: Vec4::new(0.12, 1.0, 1.0, 0.6),
            extra: Vec4::new(0.5, 2.5, 1.0, 1.0),
            ..Self::lit(Vec4::ONE)
        }
    }

    /// How far the waves of this water lift its surface at a place seen from
    /// above, `elapsed` seconds after the start ([`Time::elapsed`]). Add it to
    /// the height of the water, so that boats and swimmers ride the waves.
    ///
    /// [`Time::elapsed`]: crate::time::Time::elapsed
    pub fn wave_height(&self, place: Vec2, elapsed: f32) -> f32 {
        // The same sum as `waves` in shaders/surfaces/water.wgsl.
        const DIRECTIONS: [Vec2; 5] = [
            Vec2::new(0.80, 0.60),
            Vec2::new(-0.45, 0.89),
            Vec2::new(0.98, -0.20),
            Vec2::new(0.24, -0.97),
            Vec2::new(-0.83, -0.56),
        ];
        let place = place / self.params.z.max(0.01);
        let time = elapsed * self.params.y;
        let (mut height, mut frequency, mut amplitude) = (0.0, 0.55f32, 0.5);
        for direction in DIRECTIONS {
            let phase = direction.dot(place) * frequency + time * (9.8 * frequency).sqrt() * 0.5;
            height += phase.sin() * amplitude;
            frequency *= 1.83;
            amplitude *= 0.52;
        }
        height * self.params.x
    }

    /// Snow settles on surfaces facing up, and ice shows on steep ones.
    pub fn snow_ice() -> Self {
        Self {
            surface: Surface::SnowIce,
            color: srgb(0.93, 0.96, 1.0),
            color2: srgb(0.36, 0.66, 0.84),
            params: Vec4::new(0.5, 1.0, 0.7, 1.0),
            extra: Vec4::new(1.0, 0.0, 0.0, 0.0),
            ..Self::lit(Vec4::ONE)
        }
    }

    /// Turf and earth, for the floor of a landscape.
    pub fn ground() -> Self {
        Self {
            surface: Surface::Ground,
            color: srgb(0.30, 0.46, 0.16),
            color2: srgb(0.42, 0.30, 0.17),
            params: Vec4::new(1.0, 1.0, 1.0, 0.5),
            extra: Vec4::new(0.0, 0.0, 0.35, 0.0),
            ..Self::lit(Vec4::ONE)
        }
    }

    /// Ground that players can dig in, see [`Surface::Terrain`].
    pub fn terrain() -> Self {
        let earth = srgb(0.43, 0.31, 0.21);
        Self {
            surface: Surface::Terrain,
            color: srgb(0.37, 0.52, 0.18),
            color2: srgb(0.70, 0.60, 0.48),
            emissive: srgb(0.86, 0.74, 0.53).truncate(),
            params: Vec4::new(1.0, 1.0, -100.0, 0.66),
            extra: earth.truncate().extend(1.0),
            ..Self::lit(Vec4::ONE)
        }
    }

    /// The same look for a thing that heat melts. `inside` is the color where it
    /// broke open, and `glow` how strong hot places shine, usually 1.
    pub fn melting(&self, inside: Vec4, glow: f32) -> Self {
        Self {
            surface: Surface::Melt,
            color2: inside,
            extra: Vec4::new(
                self.extra.x,
                glow,
                0.0,
                (self.surface == Surface::Rock) as u32 as f32,
            ),
            height_texture: None,
            transparency: Transparency::None,
            double_sided: false,
            shader: None,
            values: BTreeMap::new(),
            images: BTreeMap::new(),
            numbers: Vec::new(),
            adds: false,
            no_fog: false,
            covers: false,
            plain_shadow: false,
            no_shadows: false,
            ..self.clone()
        }
    }

    /// See [`Surface::Rock`]. Looks best on [`Mesh::rock`].
    pub fn rock() -> Self {
        Self {
            surface: Surface::Rock,
            params: Vec4::new(0.0, 0.92, 1.0, 1.0),
            extra: Vec4::new(0.0, 0.0, 0.0, 1.0),
            ..Self::lit(srgb(0.55, 0.53, 0.50))
        }
    }

    /// Use with [`Mesh::railway`].
    pub fn railway() -> Self {
        Self::lit(Vec4::ONE).metallic_roughness(0.0, 0.5)
    }

    /// Leads a path through a [`Surface::Ground`] without a `texture`. The mesh
    /// is a square such as [`Mesh::plane`], and `width` is how much of it the
    /// path takes up. Squares with the same width fit together. The numbers
    /// are in `emissive`, as ground does not glow.
    pub fn with_path(mut self, shape: super::PathShape, width: f32) -> Self {
        self.emissive = Vec3::new(shape.number(), width, 0.0);
        self
    }

    /// Lays a road on the bare earth of a [`Surface::Ground`]. With a
    /// `texture`, its alpha says where the road is.
    pub fn with_road(mut self, road: Road) -> Self {
        self.extra.w = road.number();
        self
    }

    /// Paints an edge along every path of a [`Surface::Ground`]: wherever
    /// turf meets bare earth, `width` meters wide. With a `texture`, its alpha
    /// says where the edge shows.
    pub fn with_path_edge(mut self, edge: super::PathEdge, width: f32) -> Self {
        self.extra.y = edge.number();
        self.extra.z = width;
        self
    }

    /// Use with [`Mesh::grass`] and [`Mesh::bushes`]. `emissive` is the color
    /// of the flowers, and the last number of `extra` the share of them that
    /// shows.
    pub fn grass() -> Self {
        Self {
            surface: Surface::Grass,
            color: srgb(0.66, 0.86, 0.32),
            color2: srgb(0.12, 0.38, 0.17),
            emissive: srgb(1.0, 0.42, 0.62).truncate(),
            params: Vec4::new(0.35, 1.0, 1.0, 0.0),
            extra: Vec4::new(0.5, 1.0, 60.0, 0.4),
            ..Self::lit(Vec4::ONE)
        }
    }

    /// Darker and calmer than grass, with more blossoms. Use with
    /// [`Mesh::bushes`].
    pub fn bush() -> Self {
        Self {
            color: srgb(0.36, 0.62, 0.26),
            color2: srgb(0.15, 0.36, 0.20),
            params: Vec4::new(0.3, 1.0, 0.6, 0.0),
            extra: Vec4::new(0.35, 1.0, 60.0, 0.7),
            ..Self::grass()
        }
    }
}

#[derive(Component, Debug, Clone, Copy)]
#[require(Transform)]
pub struct MeshRenderer {
    pub mesh: Handle<Mesh>,
    pub material: Handle<Material>,
}

#[derive(Component, Debug, Clone, Copy)]
#[require(Transform)]
pub struct Sprite {
    pub image: Option<Handle<Image>>,
    /// Size in world units, before the transform's scale.
    pub size: Vec2,
    pub color: Vec4,
    /// Part of the image to show: left, top, right, bottom in 0..1.
    pub region: Vec4,
    pub flip_x: bool,
    pub flip_y: bool,
    /// Shows its picture as it is, whatever [`Light2d`](super::Light2d)s
    /// there are: for the sky, fire, and everything of the interface.
    pub unlit: bool,
}

impl Default for Sprite {
    fn default() -> Self {
        Self {
            image: None,
            size: Vec2::ONE,
            color: Vec4::ONE,
            region: Vec4::new(0.0, 0.0, 1.0, 1.0),
            flip_x: false,
            flip_y: false,
            unlit: false,
        }
    }
}

/// For worlds seen from above: of the sprites with this at the same Z, whoever stands
/// lower in the picture is in front. So one walks behind a tree and in front of it.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[require(Sprite)]
#[serde(default)]
pub struct SpriteFoot {
    /// How far below the middle of the object it stands on the ground, in meters.
    pub below: f32,
}

impl SpriteFoot {
    /// By how much Z it can move at most, so that it stays in its layer.
    pub const MOST: f32 = 0.2;
    /// For every meter up.
    const STEP: f32 = 0.001;

    /// How much further back a sprite is drawn whose object is at this height.
    pub(super) fn back(self, y: f32) -> f32 {
        ((y - self.below) * Self::STEP).clamp(-Self::MOST, Self::MOST)
    }
}

/// A camera-facing quad, drawn for one frame.
#[derive(Debug, Clone, Copy)]
pub struct Billboard {
    pub position: Vec3,
    pub size: f32,
    /// Multiplies the width. 1 is a square.
    pub squeeze: f32,
    pub rotation: f32,
    /// Draws a streak this long, ending at `position`, instead of a square.
    /// Replaces `rotation`. Zero turns it off.
    pub stretch: Vec3,
    pub color: Vec4,
    pub region: Vec4,
    pub image: Option<Handle<Image>>,
    /// Adds light instead of covering, for fire and sparks.
    pub additive: bool,
    /// Fades out over this distance before it meets something solid, so that
    /// smoke does not end in a hard line at a wall. Zero turns it off.
    pub soft: f32,
    /// How much the scene's light falls on it: 0 shows its own color, 1 shades
    /// it like a small ball of cloth. Only in 3D.
    pub lit: f32,
}

/// Billboards to draw this frame. Particles fill this in every frame.
#[derive(Resource, Debug, Default)]
pub struct Billboards(pub Vec<Billboard>);

/// A thin line in the world, hidden by what is in front of it.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub from: Vec3,
    pub to: Vec3,
    /// Linear color and opacity.
    pub color: Vec4,
}

/// Lines to draw this frame, for debugging. Emptied when the next one starts.
#[derive(Resource, Debug, Default)]
pub struct Lines(pub Vec<Line>);

/// Sunlight, shining along the transform's forward direction. Casts shadows.
/// Only the first one is used.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct DirectionalLight {
    pub color: Vec3,
    pub intensity: f32,
    pub shadows: bool,
}

impl Default for DirectionalLight {
    fn default() -> Self {
        Self {
            color: Vec3::new(1.0, 0.95, 0.86),
            intensity: 3.0,
            shadows: true,
        }
    }
}

/// Up to 256 shine in one picture, those nearest to the camera first. It only
/// costs time where its light falls, so keep the range as small as possible.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct PointLight {
    pub color: Vec3,
    pub intensity: f32,
    pub range: f32,
}

impl Default for PointLight {
    fn default() -> Self {
        Self {
            color: Vec3::ONE,
            intensity: 10.0,
            range: 10.0,
        }
    }
}

/// Makes the [`PointLight`] of the same object a spotlight, which shines along
/// the transform's forward direction. It casts no shadows.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SpotCone {
    /// From the middle of the cone to its edge, in radians.
    pub angle: f32,
    /// How much of the cone fades towards its edge, 0 to 1.
    pub softness: f32,
}

impl Default for SpotCone {
    fn default() -> Self {
        Self {
            angle: 0.5,
            softness: 0.3,
        }
    }
}

impl SpotCone {
    /// Where the light begins to fade and where it ends.
    pub(super) fn cosines(self) -> (f32, f32) {
        let angle = self.angle.clamp(0.01, std::f32::consts::FRAC_PI_2);
        let inner = (angle * (1.0 - self.softness.clamp(0.0, 1.0))).cos();
        // They must differ, or the edge would have no width at all.
        (inner.max(angle.cos() + 0.0005), angle.cos())
    }
}

/// Multiplies the color of one object's [`MeshRenderer`], so that many can share
/// a material and still differ. They are drawn together all the same.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct Tint(pub Vec4);

/// An object that is shown but casts no shadow.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct NoShadow;

/// A see-through object that casts the shadow of a solid one, such as a bottle
/// of dark glass. Others that are see-through cast none.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct FullShadow;

/// An object that casts a shadow but is not shown itself: a simple shape in
/// place of many small ones, or a player who only sees the own shadow.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct OnlyShadow;

/// An object whose mesh is not drawn, neither itself nor its shadow, because something
/// else is shown in its place. It is still there for everything else: physics can take
/// its shape, and figures walk around it. Set it with
/// [`show_mesh`](super::show_mesh).
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct Unshown;

/// An object that keeps all its triangles however far away it is. Others get
/// fewer of them, see [`Culling::steps`]. For what lies right below something
/// else, such as a can and its label: a rougher can would poke through.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct AllTriangles;

/// An object whose shader puts it somewhere else than its mesh is, so that
/// this says nothing about whether it is in view. It is always drawn.
#[derive(Component, Debug, Clone, Copy, PartialEq, Default)]
pub struct AlwaysDrawn;

/// Light from everywhere and fog that do not come from the [`Environment`]'s
/// sky. For worlds with rules of their own, such as those of three.js scripts.
/// Without this resource the sky decides. See also [`OwnLight`].
#[derive(Resource, Debug, Clone, Copy, PartialEq)]
pub struct PlainLight {
    /// Falls on what faces up.
    pub above: Vec3,
    /// Falls on what faces down.
    pub below: Vec3,
    pub fog: FogShape,
    /// Shows bright light as film does, which never becomes plain white all at
    /// once. Without it, light is shown as it is.
    pub film: bool,
    /// What smooth things mirror in place of the sky.
    pub mirrored: Option<MirroredColors>,
}

/// Colors of the surroundings that smooth things mirror.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MirroredColors {
    pub above: Vec3,
    /// At the horizon.
    pub middle: Vec3,
    pub below: Vec3,
    /// Shows more than the three colors.
    pub picture: MirroredPicture,
}

/// What smooth things mirror besides the colors in [`MirroredColors`], and how bright it is.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum MirroredPicture {
    #[default]
    None,
    /// The image in [`Skybox::image`](super::Skybox::image).
    Sky(f32),
    /// The surroundings at the top, and below them the same for five steps of roughness, as
    /// `own_picture` in `lighting.wgsl` reads it. Only shows while the sky has no image.
    Image(Handle<Image>, f32),
}

/// The [`PlainLight`] of one [`Camera`], in place of that of the world.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct OwnLight(pub PlainLight);

/// How fog grows with the distance. Its color is [`Environment::horizon`].
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum FogShape {
    /// As [`Environment::fog_density`] says.
    #[default]
    Usual,
    /// The same, but thinner close by and thicker far away.
    Squared,
    /// From none at the first distance to nothing else at the second.
    Between(f32, f32),
}

/// Changes to the finished picture that give a scene its mood. Start from
/// [`Look::preset`] and adjust.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    /// Brightness, 1 for unchanged.
    pub exposure: f32,
    /// 1 for unchanged, more makes darks darker and lights lighter.
    pub contrast: f32,
    /// 0 is gray, 1 unchanged, more is more colorful.
    pub saturation: f32,
    /// Below 0 is colder and bluer, above 0 warmer and more orange.
    pub temperature: f32,
    /// How much bright places glow into their surroundings.
    pub bloom: f32,
    /// How bright a place must be to glow, 0 to 1.
    pub bloom_threshold: f32,
    /// How dark the corners of the picture get.
    pub vignette: f32,
    /// Lifts the darkest parts to a soft gray, as on old film.
    pub fade: f32,
    /// Fine noise over the picture.
    pub grain: f32,
    /// How much what is nearer or farther than `focus` gets blurred, as by the lens of
    /// a camera, 0 to 1.
    pub blur: f32,
    /// How far away things are sharp, in meters. Zero always looks at what is in the
    /// middle of the picture, and takes a moment for it.
    pub focus: f32,
    /// How much the eye gets used to dark and bright places, 0 to 1. `exposure` counts
    /// on top of it.
    pub adaptation: f32,
}

/// Ready-made looks. See [`Look::preset`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LookPreset {
    /// The picture as the lighting made it. Costs nothing.
    Plain,
    /// A little glow and contrast. Suits almost everything.
    Natural,
    /// Strong colors, for cheerful games.
    Vivid,
    /// Evening light and a soft glow.
    Warm,
    /// Bluish and clear, for snow, night and steel.
    Cold,
    /// Darker corners, deep contrast and calm colors.
    Cinematic,
    /// Bright, soft and glowing.
    Dreamy,
    /// Nearly black and white, with grain.
    Noir,
    /// Faded colors and grain, like an old photograph.
    Retro,
}

impl LookPreset {
    /// Reads a name, in upper or lower case.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|look| format!("{look:?}").eq_ignore_ascii_case(name))
    }

    pub const ALL: [Self; 9] = [
        Self::Plain,
        Self::Natural,
        Self::Vivid,
        Self::Warm,
        Self::Cold,
        Self::Cinematic,
        Self::Dreamy,
        Self::Noir,
        Self::Retro,
    ];
}

impl Default for Look {
    fn default() -> Self {
        Self::preset(LookPreset::Plain)
    }
}

impl Look {
    pub fn preset(preset: LookPreset) -> Self {
        let plain = Self {
            exposure: 1.0,
            contrast: 1.0,
            saturation: 1.0,
            temperature: 0.0,
            bloom: 0.0,
            bloom_threshold: 0.7,
            vignette: 0.0,
            fade: 0.0,
            grain: 0.0,
            blur: 0.0,
            focus: 0.0,
            adaptation: 0.0,
        };
        match preset {
            LookPreset::Plain => plain,
            LookPreset::Natural => Self {
                contrast: 1.08,
                saturation: 1.08,
                bloom: 0.2,
                bloom_threshold: 0.8,
                vignette: 0.18,
                ..plain
            },
            LookPreset::Vivid => Self {
                exposure: 1.05,
                contrast: 1.15,
                saturation: 1.35,
                bloom: 0.25,
                bloom_threshold: 0.8,
                vignette: 0.12,
                ..plain
            },
            LookPreset::Warm => Self {
                exposure: 1.05,
                contrast: 1.1,
                saturation: 1.12,
                temperature: 0.45,
                bloom: 0.35,
                bloom_threshold: 0.7,
                vignette: 0.3,
                ..plain
            },
            LookPreset::Cold => Self {
                contrast: 1.12,
                saturation: 0.9,
                temperature: -0.45,
                bloom: 0.25,
                bloom_threshold: 0.8,
                vignette: 0.25,
                ..plain
            },
            LookPreset::Cinematic => Self {
                exposure: 0.95,
                contrast: 1.25,
                saturation: 0.88,
                temperature: 0.12,
                bloom: 0.3,
                bloom_threshold: 0.75,
                vignette: 0.5,
                fade: 0.25,
                grain: 0.25,
                ..plain
            },
            LookPreset::Dreamy => Self {
                exposure: 1.12,
                contrast: 0.94,
                saturation: 1.1,
                temperature: 0.15,
                bloom: 0.7,
                bloom_threshold: 0.55,
                vignette: 0.2,
                fade: 0.35,
                ..plain
            },
            LookPreset::Noir => Self {
                contrast: 1.35,
                saturation: 0.06,
                bloom: 0.25,
                bloom_threshold: 0.75,
                vignette: 0.6,
                grain: 0.6,
                ..plain
            },
            LookPreset::Retro => Self {
                contrast: 0.95,
                saturation: 0.7,
                temperature: 0.3,
                bloom: 0.2,
                bloom_threshold: 0.75,
                vignette: 0.45,
                fade: 0.7,
                grain: 0.5,
                ..plain
            },
        }
    }

    /// The preset with exactly these numbers, if there is one.
    pub fn name(&self) -> Option<LookPreset> {
        LookPreset::ALL
            .into_iter()
            .find(|preset| Self::preset(*preset) == *self)
    }

    /// Whether the picture stays as it is, so no work is needed.
    pub fn is_plain(&self) -> bool {
        *self == Self::preset(LookPreset::Plain)
    }
}

#[derive(Resource, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Environment {
    pub sky: Vec4,
    pub horizon: Vec4,
    /// Clouds, stars, a picture. See [`SkyPreset`](super::SkyPreset) for
    /// ready-made skies.
    pub skybox: super::Skybox,
    /// Strength of light coming from the sky.
    pub ambient: f32,
    pub fog_density: f32,
    /// How much the sun and lamps show in the air itself: beams through a window, between
    /// trees and below a street lamp. Zero for clear air, 1 for a dusty hall. Needs the
    /// quality of glow.
    pub air_light: f32,
    /// How far sharp shadows reach around the camera, in meters. With high
    /// quality, softer ones go on to three times as far.
    pub shadow_distance: f32,
    /// Width of a shadow map in pixels. More is sharper and costs more. There
    /// are several, for near and far. Only ultra quality goes above 2048.
    pub shadow_resolution: u32,
    /// How blurred the edges of shadows are, 0 to 3.
    pub shadow_softness: f32,
    /// How dark shadows are, 0 to 1.
    pub shadow_strength: f32,
    /// How dark corners and gaps between things get, 0 to 1. Zero turns it off.
    pub ambient_occlusion: f32,
    /// How far away something can be and still darken a place.
    pub ambient_occlusion_radius: f32,
    /// How far things melt into what they touch, in meters: a rock into the
    /// sand around it, a wall into the floor. Zero keeps every edge hard. Only
    /// shows when [`QualityPart::SoftEdges`] is on. See [`EdgeBlend`] for
    /// single things.
    pub edge_blend: f32,
    /// How deep the bumps of the ground and of height maps look from close by,
    /// 0 for flat. They are painted, so the outline of things stays the same.
    pub relief: f32,
    /// Smooth surfaces and water mirror what is on the screen, and water bends
    /// the view of what lies below it.
    pub reflections: bool,
    /// The mood of the finished picture.
    pub look: Look,
    /// The middle of the square that keeps trails in snow, as X and Z.
    pub trail_center: Vec2,
    /// The width of that square. Smaller gives finer trails.
    pub trail_size: f32,
    /// Seconds until snow has filled a trail again. Zero keeps trails.
    pub trail_refill: f32,
}

impl Default for Environment {
    fn default() -> Self {
        Self {
            sky: srgb(0.14, 0.42, 0.88),
            horizon: srgb(0.74, 0.86, 0.95),
            skybox: super::Skybox::default(),
            ambient: 0.6,
            fog_density: 0.004,
            air_light: 0.0,
            shadow_distance: 30.0,
            shadow_resolution: 2048,
            shadow_softness: 1.0,
            shadow_strength: 1.0,
            ambient_occlusion: 0.6,
            ambient_occlusion_radius: 0.8,
            edge_blend: 0.15,
            relief: 1.0,
            reflections: true,
            look: Look::default(),
            trail_center: Vec2::ZERO,
            trail_size: 64.0,
            trail_refill: 0.0,
        }
    }
}

/// Something that its surroundings react to: grass bends away from it and water
/// makes rings around it. The eight nearest to the camera are used.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct Presence {
    pub radius: f32,
}

impl Default for Presence {
    fn default() -> Self {
        Self { radius: 0.8 }
    }
}

/// How much something melts into what it touches, see
/// [`Environment::edge_blend`]. It counts for everything below it too, and
/// all of that is one thing: its parts keep hard edges between each other.
///
/// Things without it blend fully, apart from characters with bones, which
/// keep their edges.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[serde(default)]
pub struct EdgeBlend {
    /// 0 keeps its edges hard, 1 blends them fully.
    pub amount: f32,
}

impl Default for EdgeBlend {
    fn default() -> Self {
        Self { amount: 1.0 }
    }
}

/// What the last picture took to draw. The renderer writes it after every
/// frame, for profilers and for deciding which quality a computer can keep up.
#[derive(Resource, Debug, Clone, Copy, Default, PartialEq)]
pub struct FrameStats {
    /// Calls to the graphics card that draw something, in all passes.
    pub draws: u32,
    /// Objects drawn, counting one for every pass it is in.
    pub objects: u32,
    /// Triangles sent, in all passes.
    pub triangles: u64,
    /// Triangles of what the cameras see, each counted once however many
    /// passes draw it.
    pub in_view: u64,
    /// Objects and pieces of large meshes that were left out because they are
    /// behind something else.
    pub hidden: u32,
    /// What is left out for now: objects whose shaders the browser or the
    /// graphics driver still gets ready, and large meshes and images on their
    /// way to the graphics card. 0 once everything shows, which is the moment
    /// to take a loading screen away.
    pub missing: u32,
    /// Programs of materials that nothing in the picture needs yet, and that still have
    /// to be made. With them ready, nothing stops the game when they are first seen.
    pub preparing: u32,
    /// How many pictures of the screen were drawn so far, without those that cameras
    /// draw onto images. Scripts can run several times
    /// between two of them, for example after a long load.
    pub pictures: u32,
    /// Passes over the scene or the screen.
    pub passes: u32,
    /// Memory of the graphics card that images on models and sprites take, in
    /// bytes.
    pub image_memory: u64,
    /// How many more bytes they would take without [`ImageCompression`](super::ImageCompression).
    pub image_memory_saved: u64,
    /// The same for the meshes.
    pub mesh_memory: u64,
    /// Milliseconds the processor spent preparing the picture. The time the
    /// graphics card needs is not in it.
    pub prepare_ms: f32,
}

/// What the renderer leaves out on top of what is outside of the picture. A
/// resource: without it, everything is on. The picture looks the same either
/// way, so turning it off is only good for measuring.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct Culling {
    /// Things that are behind other things.
    pub hidden: bool,
    /// Parts of large meshes, such as a field of grass.
    pub pieces: bool,
    /// Triangles too small to see: models have simpler versions of themselves
    /// for when they are far away, which the engine makes while the game runs.
    pub steps: bool,
    /// Shadows of things that stand still, which are kept from picture to
    /// picture.
    pub shadows: bool,
    /// Draw calls: different things that stand still and share a material are
    /// joined into one mesh (static batching), until one of them moves.
    pub joined: bool,
}

impl Default for Culling {
    fn default() -> Self {
        Self {
            hidden: true,
            pieces: true,
            steps: true,
            shadows: true,
            joined: true,
        }
    }
}

/// Materials that are ready to use but may never be, such as those that come
/// with the engine. A browser takes seconds to prepare some of them, so these
/// wait until something that has them comes into view.
#[derive(Resource, Debug, Clone, Default)]
pub struct SpareMaterials(pub Vec<Handle<Material>>);

/// How everything is drawn, to look at a scene the way a modelling program
/// shows it. A resource: without it, things are drawn as they are.
#[derive(
    Resource,
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Default,
    Serialize,
    Deserialize,
)]
pub enum ViewMode {
    /// With materials, light and all effects.
    #[default]
    Material,
    /// In one plain gray, lit from the camera, to see the shapes.
    Solid,
    /// Only the edges of the triangles, each object in a color of its own.
    Wire,
}

impl ViewMode {
    pub const ALL: [Self; 3] = [Self::Material, Self::Solid, Self::Wire];

    pub fn name(self) -> &'static str {
        match self {
            Self::Material => "material",
            Self::Solid => "solid",
            Self::Wire => "wire",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }
}

/// How much the picture may cost. A setting of the player's computer, not of
/// a scene: it only ever takes away from what the scene's [`Environment`]
/// asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Serialize, Deserialize)]
pub enum QualityLevel {
    /// For computers and phones on which even [`QualityLevel::Low`] is slow: half
    /// the width and height, no shadows and no soft edges.
    Lowest,
    /// For old laptops and phones: a smaller picture that is stretched, small
    /// shadows, no corner shade, mirror images or glow, plain water and snow,
    /// less grass, and fewer triangles.
    Low,
    /// Corner shade and glow, but no mirror images, and fewer triangles from
    /// nearer on.
    Medium,
    /// Everything the scene asks for.
    #[default]
    High,
    /// The same with the largest shadows, and full models from further away.
    Ultra,
}

impl QualityLevel {
    pub const ALL: [Self; 5] = [
        Self::Lowest,
        Self::Low,
        Self::Medium,
        Self::High,
        Self::Ultra,
    ];

    /// As settings, scripts and pages write it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Lowest => "lowest",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|level| level.name() == name)
    }

    /// The next finer one that `auto_tune` may go up to.
    pub(crate) fn higher(self) -> Option<Self> {
        match self {
            Self::Lowest => Some(Self::Low),
            Self::Low => Some(Self::Medium),
            Self::Medium => Some(Self::High),
            Self::High | Self::Ultra => None,
        }
    }

    /// The next cheaper one, if there is one.
    pub fn lower(self) -> Option<Self> {
        match self {
            Self::Lowest => None,
            Self::Low => Some(Self::Lowest),
            Self::Medium => Some(Self::Low),
            Self::High => Some(Self::Medium),
            Self::Ultra => Some(Self::High),
        }
    }
}

/// How everything is drawn. Changing it while the game runs changes the whole
/// picture at once, so a game can leave the choice to its player.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum ArtStyle {
    /// Soft shading, fine grass and rippling water.
    #[default]
    Stylized,
    /// Flat facets and plain colors. Things show their [`LowPoly`] version
    /// from everywhere, and meshes the one in [`SimpleMeshes`].
    LowPoly,
    /// For 2D games. Sprites show the picture that [`PixelImages`] has for
    /// theirs. Everything else looks as in [`ArtStyle::Stylized`].
    PixelArt,
}

/// Whether the finished picture is made of colored letters, as on an old terminal. It
/// goes with every [`ArtStyle`]. The interface stays as it is, so that it can be read.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ascii(pub bool);

impl ArtStyle {
    pub const ALL: [Self; 3] = [Self::Stylized, Self::LowPoly, Self::PixelArt];

    /// The name for scripts and web pages.
    pub fn name(self) -> &'static str {
        match self {
            Self::Stylized => "stylized",
            Self::LowPoly => "low poly",
            Self::PixelArt => "pixel art",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        let mut all = Self::ALL.into_iter();
        all.find(|style| style.name().eq_ignore_ascii_case(name.trim()))
    }

    /// Between stylized and low poly, for a button that switches.
    pub fn other(self) -> Self {
        match self {
            Self::Stylized => Self::LowPoly,
            Self::LowPoly | Self::PixelArt => Self::Stylized,
        }
    }
}

/// Pixel-art versions of images, for [`ArtStyle::PixelArt`]. Both pictures of a
/// pair have to be laid out the same, because a sprite keeps its size and its
/// region.
#[derive(Resource, Debug, Clone, Default)]
pub struct PixelImages(std::collections::HashMap<u32, Handle<Image>>);

impl PixelImages {
    /// Shows `pixels` wherever a sprite shows `image`.
    pub fn insert(&mut self, image: Handle<Image>, pixels: Handle<Image>) {
        self.0.insert(image.index, pixels);
    }

    pub fn remove(&mut self, image: Handle<Image>) {
        self.0.remove(&image.index);
    }

    pub fn get(&self, image: Handle<Image>) -> Option<Handle<Image>> {
        self.0.get(&image.index).copied()
    }
}

/// Simpler meshes that take the place of others in [`ArtStyle::LowPoly`]: a
/// lake of large facets for one of fine waves, tufts for blades of grass.
#[derive(Resource, Debug, Clone, Default)]
pub struct SimpleMeshes(std::collections::HashMap<u32, Handle<Mesh>>);

impl SimpleMeshes {
    /// Shows `simple` wherever `mesh` would be.
    pub fn insert(&mut self, mesh: Handle<Mesh>, simple: Handle<Mesh>) {
        self.0.insert(mesh.index, simple);
    }

    pub fn remove(&mut self, mesh: Handle<Mesh>) {
        self.0.remove(&mesh.index);
    }

    pub fn get(&self, mesh: Handle<Mesh>) -> Option<Handle<Mesh>> {
        self.0.get(&mesh.index).copied()
    }
}

/// How large the images on models are when they are sent to the graphics card.
/// Smaller ones need less of its memory. Images for sprites and interfaces and
/// pixel art always keep their size.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TextureSize {
    /// Goes with the quality: a quarter on low, half on medium, or else full.
    #[default]
    Auto,
    Full,
    Half,
    Quarter,
}

impl TextureSize {
    pub const ALL: [Self; 4] = [Self::Auto, Self::Full, Self::Half, Self::Quarter];

    /// As scripts write it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::Full => "full",
            Self::Half => "half",
            Self::Quarter => "quarter",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.name() == name)
    }
}

/// How fine one part of the picture is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Detail {
    Off,
    Low,
    Medium,
    High,
    Ultra,
}

impl Detail {
    pub const ALL: [Self; 5] = [Self::Off, Self::Low, Self::Medium, Self::High, Self::Ultra];

    /// As settings, scripts and pages write it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Low => "low",
            Self::Medium => "medium",
            Self::High => "high",
            Self::Ultra => "ultra",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|detail| detail.name() == name)
    }
}

/// The parts of the picture that a player can set on their own. Each goes with
/// the [`QualityLevel`] until it is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QualityPart {
    /// The share of the window's width and height that is drawn: half, three
    /// quarters or all of it.
    Resolution,
    /// How edges lose their stairs. Low only smooths the finished picture, high
    /// takes four samples of every pixel along an edge, and ultra does both on
    /// a picture that is drawn one and a half times as large. It costs a lot, so
    /// only the levels high and ultra turn it on.
    Antialiasing,
    /// How sharp shadows are.
    Shadows,
    /// Ripples, the lace of the foam, and the light that waves throw on the
    /// ground below.
    Water,
    /// Bumps, cracks deep in the ice, and glitter.
    Snow,
    /// How many of the blades of grass are drawn, and from where on grass,
    /// flowers and the leaves of bushes thin out.
    Plants,
    /// Stones that stand out of the ground, and how far away they still do.
    Ground,
    /// Darker corners, where little light gets in.
    CornerShade,
    Glow,
    /// Mirror images on water and polished things.
    Reflections,
    Clouds,
    /// From how near models are drawn with fewer triangles.
    Models,
    /// Where two things touch, their colors run into each other, see
    /// [`Environment::edge_blend`]. Every level but the lowest has it on low,
    /// because finer ones cost more than most other parts.
    SoftEdges,
}

impl QualityPart {
    pub const ALL: [Self; 13] = [
        Self::Resolution,
        Self::Antialiasing,
        Self::Shadows,
        Self::Water,
        Self::Snow,
        Self::Plants,
        Self::Ground,
        Self::SoftEdges,
        Self::CornerShade,
        Self::Glow,
        Self::Reflections,
        Self::Clouds,
        Self::Models,
    ];

    /// As settings, scripts and pages write it.
    pub fn name(self) -> &'static str {
        match self {
            Self::Resolution => "resolution",
            Self::Antialiasing => "antialiasing",
            Self::Shadows => "shadows",
            Self::Water => "water",
            Self::Snow => "snow",
            Self::Plants => "plants",
            Self::Ground => "ground",
            Self::CornerShade => "corner shade",
            Self::Glow => "glow",
            Self::Reflections => "reflections",
            Self::Clouds => "clouds",
            Self::Models => "models",
            Self::SoftEdges => "soft edges",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|part| part.name() == name)
    }

    /// What it can be set to. Every choice changes the picture.
    pub fn choices(self) -> &'static [Detail] {
        use Detail::*;
        match self {
            Self::Shadows => &[Off, Low, Medium, High, Ultra],
            Self::Antialiasing | Self::SoftEdges => &[Off, Low, High, Ultra],
            Self::Plants | Self::Ground | Self::Clouds | Self::Models => {
                &[Low, Medium, High, Ultra]
            }
            Self::Resolution | Self::Water | Self::Snow => &[Low, Medium, High],
            Self::CornerShade | Self::Glow => &[Off, High],
            Self::Reflections => &[Off, Medium, High, Ultra],
        }
    }

    /// What goes with a level.
    pub fn at(self, level: QualityLevel) -> Detail {
        let wanted = match (self, level) {
            (Self::Resolution, QualityLevel::Lowest) => Detail::Low,
            (Self::Antialiasing | Self::Shadows | Self::SoftEdges, QualityLevel::Lowest) => {
                Detail::Off
            }
            (Self::Resolution, QualityLevel::Low) => Detail::Medium,
            (Self::Antialiasing, QualityLevel::Low | QualityLevel::Medium) => Detail::Off,
            (Self::Resolution | Self::Antialiasing, _) => Detail::High,
            (Self::SoftEdges, _) => Detail::Low,
            (Self::Reflections, level) if level < QualityLevel::High => Detail::Off,
            (Self::CornerShade | Self::Glow, level) if level < QualityLevel::Medium => Detail::Off,
            (_, QualityLevel::Lowest | QualityLevel::Low) => Detail::Low,
            (_, QualityLevel::Medium) => Detail::Medium,
            (_, QualityLevel::High) => Detail::High,
            (_, QualityLevel::Ultra) => Detail::Ultra,
        };
        // The finest there is, or for things that are on or off, on.
        let choices = self.choices().iter().copied();
        choices
            .clone()
            .find(|choice| *choice >= wanted)
            .unwrap_or(choices.last().expect("every part has choices"))
    }
}

/// The parts that were set on their own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(from = "Vec<Option<Detail>>", into = "Vec<Option<Detail>>")]
pub struct QualityParts([Option<Detail>; QualityPart::ALL.len()]);

/// Settings that were saved before a part was added stay readable.
impl From<Vec<Option<Detail>>> for QualityParts {
    fn from(saved: Vec<Option<Detail>>) -> Self {
        let mut parts = Self::default();
        parts
            .0
            .iter_mut()
            .zip(saved)
            .for_each(|(to, from)| *to = from);
        parts
    }
}

impl From<QualityParts> for Vec<Option<Detail>> {
    fn from(parts: QualityParts) -> Self {
        parts.0.to_vec()
    }
}

/// The quality in use, and whether it may go down on its own.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Quality {
    pub level: QualityLevel,
    /// Parts of the picture that do not go with the level, see
    /// [`Quality::set_part`].
    pub parts: QualityParts,
    /// Makes the picture cheaper whenever the game stays below
    /// [`Quality::SLOWEST`] pictures a second. In 3D the picture first gets
    /// smaller, and larger again when there is room, unless
    /// [`QualityPart::Resolution`] was set. If that is not enough, the level
    /// steps down. That never steps up again by itself, except with
    /// [`Quality::starts_low`].
    pub auto_tune: bool,
    /// The share of the usual width and height that `auto_tune` draws now. It
    /// is found out anew in every game.
    #[serde(skip_serializing)]
    pub auto_resolution: f32,
    /// For phones and tablets: with `auto_tune`, the game starts on
    /// [`QualityLevel::Low`] with a small picture, and goes up while it stays fast. The other
    /// way round, a weak phone would stand still before anything steps down.
    #[serde(skip)]
    pub starts_low: bool,
    /// The share of the window's width and height that is drawn, in place of what
    /// [`QualityPart::Resolution`] says, see [`Quality::set_resolution`].
    #[serde(skip)]
    pub own_resolution: Option<f32>,
    /// Only flat pictures are on the screen, as in a 2D game. They cost little
    /// and show every lost pixel, so they are drawn in full on every level. The
    /// engine finds this out from the cameras.
    #[serde(skip)]
    pub flat: bool,
    /// Can be changed at any time. The images follow over the next pictures.
    pub textures: TextureSize,
}

impl Default for Quality {
    fn default() -> Self {
        Self {
            level: QualityLevel::High,
            parts: QualityParts::default(),
            auto_tune: false,
            auto_resolution: 1.0,
            starts_low: false,
            own_resolution: None,
            flat: false,
            textures: TextureSize::Auto,
        }
    }
}

impl Quality {
    /// Pictures a second below which [`Quality::auto_tune`] steps down.
    pub const SLOWEST: f32 = 50.0;
    /// Seconds that it watches before it decides.
    pub const PATIENCE: f32 = 3.0;
    /// The least and the most of the window's width and height that can be drawn.
    pub const SMALLEST: f32 = 0.25;
    pub const LARGEST: f32 = 2.0;

    /// What the scene asks for, cut down to what this level allows.
    pub fn limit(&self, environment: &Environment) -> Environment {
        let mut allowed = environment.clone();
        let shadows = self.part(QualityPart::Shadows);
        let largest_shadows = match shadows {
            Detail::Off | Detail::Low => 1024,
            Detail::Medium => 2048,
            Detail::High => 2048,
            Detail::Ultra => 4096,
        };
        allowed.shadow_resolution = allowed.shadow_resolution.min(largest_shadows);
        if shadows == Detail::Ultra {
            allowed.shadow_resolution = allowed.shadow_resolution.max(4096);
        }
        allowed.reflections &= self.part(QualityPart::Reflections) != Detail::Off;
        if self.part(QualityPart::CornerShade) == Detail::Off {
            allowed.ambient_occlusion = 0.0;
        }
        if self.part(QualityPart::Ground) < Detail::High {
            allowed.relief = 0.0;
        }
        if self.part(QualityPart::SoftEdges) == Detail::Off {
            allowed.edge_blend = 0.0;
        }
        // The colors of a look cost next to nothing, its glow does.
        if self.part(QualityPart::Glow) == Detail::Off {
            allowed.look.bloom = 0.0;
        }
        allowed
    }

    /// How fine a part of the picture is: what it was set to, or what goes with
    /// the level.
    pub fn part(&self, part: QualityPart) -> Detail {
        self.own_part(part).unwrap_or(match part {
            // Changing it builds all programs anew, which would make a slow
            // computer stop just when it steps down. So it stays as it is.
            QualityPart::Antialiasing if self.auto_tune => match self.starts_low {
                true => Detail::Low,
                false => Detail::High,
            },
            QualityPart::Resolution if self.flat => Detail::High,
            _ => part.at(self.level),
        })
    }

    /// What a part was set to on its own.
    pub fn own_part(&self, part: QualityPart) -> Option<Detail> {
        self.parts.0[part as usize]
    }

    /// Sets a part on its own, or lets it go with the level again. Something
    /// that is not among its choices changes nothing.
    pub fn set_part(&mut self, part: QualityPart, detail: Option<Detail>) {
        if detail.is_none_or(|detail| part.choices().contains(&detail)) {
            self.parts.0[part as usize] = detail;
        }
    }

    /// How many times the width and height of images are halved.
    pub fn texture_steps(&self) -> u32 {
        match (self.textures, self.level) {
            (TextureSize::Full, _) => 0,
            (TextureSize::Half, _) => 1,
            (TextureSize::Quarter, _) => 2,
            (TextureSize::Auto, QualityLevel::Lowest | QualityLevel::Low) => 2,
            (TextureSize::Auto, QualityLevel::Medium) => 1,
            (TextureSize::Auto, _) => 0,
        }
    }

    /// How much of the window's width and height is drawn now, 0 to 1.
    pub fn resolution(&self) -> f32 {
        if let Some(share) = self.own_resolution {
            return share;
        }
        let share = match self.part(QualityPart::Resolution) {
            Detail::Off | Detail::Low => 0.5,
            Detail::Medium => 0.75,
            Detail::High | Detail::Ultra => 1.0,
        };
        match self.auto_tune && self.own_part(QualityPart::Resolution).is_none() {
            true => share * self.auto_resolution,
            false => share,
        }
    }

    /// Draws so much of the window's width and height, from [`Quality::SMALLEST`] to
    /// [`Quality::LARGEST`]. More than 1 is drawn larger and shrunk, which smooths
    /// everything (*supersampling*). `None` goes with the quality again.
    pub fn set_resolution(&mut self, share: Option<f32>) {
        self.own_resolution = share.map(|share| share.clamp(Self::SMALLEST, Self::LARGEST));
    }

    /// Whether the size of the picture was chosen, so that nothing else may change it.
    pub fn has_own_resolution(&self) -> bool {
        self.own_resolution.is_some() || self.own_part(QualityPart::Resolution).is_some()
    }

    /// How large the picture is drawn, next to the window. It is stretched or
    /// shrunk to fit. More than [`Quality::resolution`] with the best
    /// antialiasing.
    pub fn render_scale(&self) -> f32 {
        let share = self.resolution();
        match self.part(QualityPart::Antialiasing) {
            Detail::Ultra => share * 1.5,
            _ => share,
        }
    }

    /// How many samples a pixel gets along the edges of things.
    pub(super) fn samples(&self) -> u32 {
        match self.part(QualityPart::Antialiasing) {
            Detail::Off | Detail::Low => 1,
            _ => 4,
        }
    }

    /// The share of the blades of grass that is drawn.
    pub(super) fn blades(&self) -> f32 {
        match self.part(QualityPart::Plants) {
            Detail::Off | Detail::Low => 0.4,
            Detail::Medium => 0.7,
            Detail::High | Detail::Ultra => 1.0,
        }
    }

    /// Up to how many meters away every blade of grass stands. Behind that
    /// they get fewer and wider.
    pub(super) fn plants_reach(&self) -> f32 {
        match self.part(QualityPart::Plants) {
            Detail::Off | Detail::Low => 10.0,
            Detail::Medium => 12.0,
            Detail::High => 16.0,
            Detail::Ultra => 28.0,
        }
    }

    /// How much further or nearer than usual models are drawn with fewer
    /// triangles.
    pub fn detail_reach(&self) -> f32 {
        match self.part(QualityPart::Models) {
            Detail::Off | Detail::Low => 0.3,
            Detail::Medium => 0.6,
            Detail::High => 1.0,
            Detail::Ultra => 2.0,
        }
    }
}

/// A second, lighter version of what a [`MeshRenderer`] on the same entity
/// shows. It is shown in [`ArtStyle::LowPoly`], and from the given distance on.
/// Things get fewer triangles from afar without it too, and keep their look.
#[derive(Component, Debug, Clone, Copy)]
#[require(Transform)]
pub struct LowPoly {
    pub mesh: Handle<Mesh>,
    pub material: Handle<Material>,
    /// From how many meters away it is shown in the stylized look too. Zero
    /// never shows it there.
    pub distance: f32,
}

impl LowPoly {
    /// Whether the stylized look shows it this far from the camera.
    pub fn shown(&self, distance: f32, quality: &Quality) -> bool {
        self.distance > 0.0 && distance > self.distance * quality.detail_reach()
    }
}

/// The triangles of everything in the scene, in view or not, as the style shows
/// it.
pub fn all_triangles(world: &mut World) -> u64 {
    // What is joined counts as what it was joined into.
    let mut objects =
        world.query_filtered::<(&MeshRenderer, Option<&LowPoly>), (Without<super::joined::Joined>, Without<Unshown>)>();
    let sprites = world.query::<&Sprite>().iter(world).count();
    let billboards = world.resource::<super::Billboards>().0.len();
    let low_poly = world.get_resource::<ArtStyle>() == Some(&ArtStyle::LowPoly);
    let simple = world.resource::<SimpleMeshes>();
    let meshes = world.resource::<Assets<Mesh>>();
    let in_meshes: u64 = objects
        .iter(world)
        .filter_map(|(object, low)| {
            let mesh = match (low_poly, low) {
                (true, Some(low)) => low.mesh,
                _ => object.mesh,
            };
            meshes.get(if low_poly {
                simple.get(mesh).unwrap_or(mesh)
            } else {
                mesh
            })
        })
        .map(|mesh| mesh.indices.len() as u64 / 3)
        .sum();
    // A flat picture is two triangles.
    in_meshes + (sprites + billboards) as u64 * 2
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixel_art_is_enlarged_by_whole_numbers_and_moves_evenly() {
        let camera = Camera {
            pixels_per_meter: 16.0,
            ..Camera::orthographic(14.0)
        };
        // 14 meters are 224 pixels, so 3 times fits a window of 720 best, and 5 one of 1080.
        for (window, times) in [((1280, 720), 3), ((1920, 1080), 5), ((300, 100), 1)] {
            let grid = PixelGrid::new(&camera, Vec2::ZERO, window, true).unwrap();
            assert_eq!(grid.times, times);
            for step in 0..200 {
                let place = Vec2::splat(step as f32 * 0.0037);
                let grid = PixelGrid::new(&camera, place, window, true).unwrap();
                let low = grid.corner;
                let far = low + IVec2::new(grid.size.0 as i32, grid.size.1 as i32) * times as i32;
                assert!(
                    low.max_element() <= 0,
                    "nothing is missing at the left or above"
                );
                assert!(far.x >= window.0 as i32 && far.y >= window.1 as i32);
                // Where a fixed place of the world is in the window.
                let (_, at) = camera.on_grid(&grid, Mat4::from_translation(place.extend(0.0)));
                let middle = low.x as f32 + grid.size.0 as f32 * 0.5 * times as f32;
                let seen = middle - at.w_axis.x * 16.0 * times as f32;
                let wanted = window.0 as f32 * 0.5 - place.x * 16.0 * times as f32;
                assert!((seen - wanted).abs() <= 1.01, "{seen} instead of {wanted}");
            }
        }
        assert!(PixelGrid::new(&camera, Vec2::ZERO, (1280, 720), false).is_none());
        assert!(PixelGrid::new(&Camera::orthographic(9.0), Vec2::ZERO, (9, 9), true).is_none());
        let world = World::new();
        let shown = camera.in_window(&world, (1280, 720)).projection;
        assert!(matches!(shown, Projection::Orthographic { height, .. } if height == 15.0));
    }

    #[test]
    fn quality_only_takes_away() {
        let scene = Environment {
            look: Look::preset(LookPreset::Warm),
            shadow_resolution: 2048,
            ..Default::default()
        };
        let at = |level| {
            Quality {
                level,
                auto_tune: false,
                ..Default::default()
            }
            .limit(&scene)
        };
        assert_eq!(at(QualityLevel::High), scene);
        // Settings from before there were soft edges.
        let old = QualityParts::from(vec![Some(Detail::Low)]);
        assert_eq!(old.0[0], Some(Detail::Low));
        assert_eq!(old.0[QualityPart::SoftEdges as usize], None);
        let low = at(QualityLevel::Low);
        assert_eq!((low.shadow_resolution, low.ambient_occlusion), (1024, 0.0));
        assert!(!low.reflections && low.look.bloom == 0.0);
        assert_eq!(low.edge_blend, scene.edge_blend);
        assert_eq!(at(QualityLevel::Lowest).edge_blend, 0.0);
        // The colors of the look stay.
        assert_eq!(low.look.temperature, scene.look.temperature);
        assert!(!at(QualityLevel::Medium).reflections);
        assert_eq!(at(QualityLevel::Ultra).shadow_resolution, 4096);

        // A scene that turned something off keeps it off on every level.
        let plain = Environment {
            ambient_occlusion: 0.0,
            reflections: false,
            ..Default::default()
        };
        let ultra = Quality {
            level: QualityLevel::Ultra,
            auto_tune: false,
            ..Default::default()
        }
        .limit(&plain);
        assert!(ultra.ambient_occlusion == 0.0 && !ultra.reflections);
    }

    #[test]
    fn parts_go_with_the_level_until_they_are_set() {
        let mut quality = Quality::default();
        for part in QualityPart::ALL {
            assert_eq!(QualityPart::from_name(part.name()), Some(part));
            for level in QualityLevel::ALL {
                assert!(part.choices().contains(&part.at(level)), "{part:?}");
                assert_eq!(QualityLevel::from_name(level.name()), Some(level));
            }
            // Each level is as fine as the one below it, or finer.
            let details = QualityLevel::ALL.map(|level| part.at(level));
            assert!(details.is_sorted(), "{part:?}: {details:?}");
        }
        quality.set_part(QualityPart::Shadows, Some(Detail::Low));
        // Water cannot be off.
        quality.set_part(QualityPart::Water, Some(Detail::Off));
        quality.level = QualityLevel::Ultra;
        assert_eq!(quality.part(QualityPart::Shadows), Detail::Low);
        assert_eq!(quality.part(QualityPart::Water), Detail::High);
        assert_eq!(quality.part(QualityPart::Glow), Detail::High);
        assert_eq!(
            quality.limit(&Environment::default()).shadow_resolution,
            1024
        );
        quality.set_part(QualityPart::Shadows, None);
        assert_eq!(quality.part(QualityPart::Shadows), Detail::Ultra);
        for level in QualityLevel::ALL {
            quality.level = level;
            let soft = match level {
                QualityLevel::Lowest => Detail::Off,
                _ => Detail::Low,
            };
            assert_eq!(quality.part(QualityPart::SoftEdges), soft);
        }
        quality.level = QualityLevel::Lowest;
        assert_eq!(quality.render_scale(), 0.5);
        assert_eq!(quality.part(QualityPart::Shadows), Detail::Off);
        quality.level = QualityLevel::Low;
        assert_eq!(quality.render_scale(), 0.75);
        // Only on its own does the picture get smaller by itself.
        quality.auto_resolution = 0.8;
        assert_eq!(quality.render_scale(), 0.75);
        quality.auto_tune = true;
        assert!((quality.render_scale() - 0.6).abs() < 0.001);
        // Flat games are drawn in full, but still get smaller if they must.
        quality.flat = true;
        assert!((quality.render_scale() - 0.8).abs() < 0.001);
        quality.flat = false;
        quality.set_part(QualityPart::Resolution, Some(Detail::High));
        assert_eq!(quality.render_scale(), 1.0);
        // A share of its own goes before all of that, and never beyond what is sensible.
        quality.set_resolution(Some(1.5));
        assert_eq!(quality.render_scale(), 1.5);
        quality.set_resolution(Some(9.0));
        assert_eq!(quality.render_scale(), Quality::LARGEST);
        quality.set_resolution(None);
        assert_eq!(quality.render_scale(), 1.0);
        // Stepping down keeps the antialiasing. On a phone it is the cheap one.
        assert_eq!(quality.part(QualityPart::Antialiasing), Detail::High);
        quality.starts_low = true;
        assert_eq!(quality.part(QualityPart::Antialiasing), Detail::Low);
        quality.level = QualityLevel::High;
        assert_eq!(quality.part(QualityPart::Antialiasing), Detail::Low);
        quality.level = QualityLevel::Low;
        (quality.starts_low, quality.auto_tune) = (false, false);
        assert_eq!(quality.part(QualityPart::Antialiasing), Detail::Off);
        quality.level = QualityLevel::Medium;
        assert_eq!(quality.samples(), 1);
        quality.level = QualityLevel::Low;
        assert_eq!(quality.part(QualityPart::Glow), Detail::Off);
    }

    #[test]
    fn the_count_of_all_triangles_goes_with_the_style() {
        let mut app = crate::app::App::new();
        let world = &mut app.world;
        let mut add = |triangles: usize| {
            let mesh = Mesh {
                indices: vec![0; triangles * 3],
                ..Default::default()
            };
            world.resource_mut::<Assets<Mesh>>().add(mesh)
        };
        let (full, low, lake, simple_lake) = (add(100), add(10), add(50), add(5));
        let material = Material::lit(Vec4::ONE);
        let material = world.resource_mut::<Assets<Material>>().add(material);
        let shown = |mesh| MeshRenderer { mesh, material };
        let variant = LowPoly {
            mesh: low,
            material,
            distance: 0.0,
        };
        world.spawn((shown(full), variant));
        world.spawn(shown(lake));
        let mut simple = world.resource_mut::<SimpleMeshes>();
        simple.insert(lake, simple_lake);
        assert_eq!(all_triangles(world), 150);
        world.insert_resource(ArtStyle::LowPoly);
        assert_eq!(all_triangles(world), 15);
    }

    #[test]
    fn low_poly_shows_from_the_distance_that_was_asked_for() {
        let variant = LowPoly {
            mesh: crate::assets::Assets::<Mesh>::default().add(Mesh::default()),
            material: crate::assets::Assets::<Material>::default().add(Material::lit(Vec4::ONE)),
            distance: 0.0,
        };
        let at = |level| Quality {
            level,
            auto_tune: false,
            ..Default::default()
        };
        let high = at(QualityLevel::High);
        // Another look is nothing that a quality may bring.
        assert!(!variant.shown(500.0, &at(QualityLevel::Low)));
        let fixed = LowPoly {
            distance: 50.0,
            ..variant
        };
        assert!(!fixed.shown(40.0, &high) && fixed.shown(60.0, &high));
        assert!(fixed.shown(40.0, &at(QualityLevel::Medium)));
    }
}
