//! The numbers that shaders get for a view, and where they come from.

use super::*;

/// How far above the calm surface and beside the water a camera still counts
/// as possibly wet, on top of the height of the waves.
pub(super) const SPLASH_ROOM: f32 = 0.5;
/// Water whose surface climbs more than this is a stream, not a lake. It has no
/// one level, so nobody can be below it.
pub(super) const LAKE_SLOPE: f32 = 0.25;
/// Also in `shaders`.
pub(super) const MAX_PRESENCES: usize = 8;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Globals {
    pub(super) view_proj: Mat4,
    pub(super) inv_view_proj: Mat4,
    pub(super) light_view_proj: Mat4,
    pub(super) shadow_maps: [Vec4; MAX_CASCADES],
    pub(super) camera: Vec4,
    pub(super) sun_direction: Vec4,
    pub(super) sun_color: Vec4,
    pub(super) sky: Vec4,
    pub(super) horizon: Vec4,
    pub(super) counts: Vec4,
    pub(super) shadows: Vec4,
    pub(super) occlusion: Vec4,
    pub(super) relief: Vec4,
    pub(super) seams: Vec4,
    pub(super) depth: Vec4,
    pub(super) water: Vec4,
    pub(super) water_area: Vec4,
    pub(super) water_color: Vec4,
    pub(super) water_deep: Vec4,
    pub(super) water_waves: Vec4,
    pub(super) trails: Vec4,
    pub(super) look: Vec4,
    pub(super) look_glow: Vec4,
    pub(super) look_grain: Vec4,
    pub(super) sky_clouds: Vec4,
    pub(super) sky_light: Vec4,
    pub(super) sky_shade: Vec4,
    pub(super) sky_glow: Vec4,
    pub(super) sky_more: Vec4,
    pub(super) sky_image: Vec4,
    pub(super) plants: Vec4,
    pub(super) detail: Vec4,
    pub(super) presences: [Vec4; MAX_PRESENCES],
    pub(super) flat_light: Vec4,
    pub(super) flat_counts: Vec4,
    pub(super) flat_lights: [LightUniform; MAX_LIGHTS],
    pub(super) around: [Vec4; around::SIDES],
    pub(super) mirror: [Vec4; 3],
    pub(super) light_above: Vec4,
    pub(super) light_below: Vec4,
    pub(super) fog: Vec4,
    pub(super) bounce_low: Vec4,
    pub(super) bounce_size: Vec4,
    pub(super) mirrored: [Vec4; 3],
    pub(super) lens: Vec4,
    pub(super) air: Vec4,
    pub(super) pixels: Vec4,
}

impl Globals {
    /// What a picture with these settings needs. The shaders ask for the same.
    pub(super) fn features(&self) -> Features {
        Features {
            clouds: self.sky_clouds.x > 0.0,
            water: self.water.w > 0.5,
            bounce: self.bounce_low.w > 0.0,
            mirrors: self.shadows.w > 0.5,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct MaterialUniform {
    pub(super) color: Vec4,
    pub(super) color2: Vec4,
    pub(super) emissive: Vec4,
    pub(super) params: Vec4,
    pub(super) extra: Vec4,
    /// Cutout limit, unlit (2 with tone mapping), see-through.
    pub(super) options: Vec4,
    pub(super) outline: Vec4,
    /// How often images repeat, and how far they are moved.
    pub(super) uv: Vec4,
    /// X and Y turn and slant images, Z is how many planes cut it.
    pub(super) slant: Vec4,
    pub(super) cuts: [Vec4; Material::MOST_CUTS],
    /// X and Y are how strong the bumps of its image are across and down.
    pub(super) bumps: Vec4,
    /// See `Fur::numbers`.
    pub(super) fur: [Vec4; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::render) struct Instance {
    pub(super) model: Mat4,
    pub(super) color: Vec4,
    /// For characters, X is where their bones start. For all meshes, Y and Z
    /// are the number of the thing they belong to, and W how much it blends
    /// into others.
    pub(super) region: Vec4,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(in crate::render) struct LineVertex {
    pub(super) position: [f32; 3],
    pub(super) color: [f32; 4],
}

/// The reach of plants counts for a camera with this tangent of half its
/// field of view, which is the usual 60 degrees.
pub(super) const PLANTS_VIEW: f32 = 0.577;
/// The share of light that every meter of air sends on when `air_light` is 1.
pub(super) const AIR: f32 = 0.05;

/// A light with its place and, for a spotlight, where it shines.
pub(in crate::render) type Lamp = (PointLight, Vec3, Option<(Vec3, SpotCone)>);

/// A body of water in the world.
pub(super) struct Water {
    /// Opposite corners of the box around it.
    pub(super) low: Vec3,
    pub(super) high: Vec3,
    pub(super) color: Vec4,
    pub(super) deep: Vec4,
    /// Wave height, speed and size, and the amount of foam.
    pub(super) params: Vec4,
    pub(super) extra: Vec4,
}

/// What shaders of other things react to.
pub(super) struct Surroundings {
    pub(super) waters: Vec<Water>,
    /// Position and radius.
    pub(super) presences: Vec<Vec4>,
}

/// The way to the sun. Straight up without one.
pub(super) fn to_sun(sun: Option<(DirectionalLight, Mat4)>) -> Vec3 {
    sun.map_or(Vec3::Y, |(_, transform)| {
        transform.z_axis.truncate().normalize_or(Vec3::Y)
    })
}

impl Renderer {
    pub(super) fn globals(
        &self,
        world: &World,
        size: (u32, u32),
        (camera, transform, own_light): (&Camera, Mat4, Option<&PlainLight>),
        sun: Option<(DirectionalLight, Mat4)>,
        shadows: Option<&SunMaps>,
        surroundings: &Surroundings,
    ) -> Globals {
        let environment = &allowed(world);
        let quality = quality_of(world);
        let skybox = &environment.skybox;
        let position = transform.w_axis.truncate();
        let aspect = size.0 as f32 / size.1 as f32;
        let view_proj = camera.sight(aspect, transform);

        let sun_color = sun.map_or(Vec3::ZERO, |(light, _)| light.color * light.intensity);

        let by_distance = |a: &Vec3, b: &Vec3| {
            a.distance_squared(position)
                .total_cmp(&b.distance_squared(position))
        };
        let mut near = surroundings.presences.clone();
        near.sort_by(|a, b| by_distance(&a.truncate(), &b.truncate()));
        near.truncate(MAX_PRESENCES);
        let mut presences = [Vec4::ZERO; MAX_PRESENCES];
        presences[..near.len()].copy_from_slice(&near);

        // How far the camera is from a body of water, seen from above.
        let beside = |water: &Water| {
            let outside = (water.low - position)
                .max(position - water.high)
                .max(Vec3::ZERO);
            outside.x.hypot(outside.z)
        };
        let water = surroundings
            .waters
            .iter()
            .filter(|water| water.high.y - water.low.y < LAKE_SLOPE)
            .min_by(|a, b| beside(a).total_cmp(&beside(b)));
        // Whether the camera can be under water at all. Waves and the size of
        // its glass decide the rest for every pixel.
        let dived = water.is_some_and(|water| {
            let reach = water.params.x.abs() + SPLASH_ROOM;
            beside(water) < SPLASH_ROOM && position.y < water.high.y + reach
        });
        let depth = match camera.projection {
            Projection::Perspective { near, far, .. } => {
                Vec4::new(near * far, 0.0, far, near - far)
            }
            Projection::Orthographic { near, far, .. } => Vec4::new(near, far - near, 1.0, 0.0),
        };

        let painted = self.sky.source.filter(|_| !self.sky.is_mirror);
        let sky = match painted {
            Some(_) => self.sky.above * skybox.image_brightness,
            None => environment.sky.truncate(),
        };
        let horizon = match painted {
            Some(_) => self.sky.around * skybox.image_brightness,
            None => environment.horizon.truncate(),
        };
        let plain = own_light.or(world.get_resource::<PlainLight>());
        // Light from the sky above and from the ground below.
        let (above, below) = match plain {
            Some(plain) => (plain.above, plain.below),
            None => (
                (sky + horizon) * 0.5 * environment.ambient,
                horizon * Vec3::new(0.34, 0.32, 0.28) * environment.ambient,
            ),
        };

        Globals {
            view_proj,
            inv_view_proj: transform * camera.matrix(aspect).inverse(),
            light_view_proj: shadows.map_or(Mat4::IDENTITY, SunMaps::matrix),
            shadow_maps: shadows.map_or([Vec4::ZERO; MAX_CASCADES], SunMaps::uniforms),
            camera: position.extend(world.resource::<Time>().elapsed as f32),
            sun_direction: to_sun(sun).extend(shadows.is_some() as u32 as f32),
            sun_color: sun_color.extend(0.0),
            sky: sky.extend(!self.format.is_srgb() as u32 as f32),
            horizon: horizon.extend(environment.fog_density),
            counts: Vec4::new(
                // Filled in when the lamps are sorted.
                0.0,
                environment.ambient,
                near.len() as f32,
                dived as u32 as f32,
            ),
            shadows: Vec4::new(
                1.0 / self.shadow_maps.size as f32,
                environment.shadow_softness.clamp(0.0, 3.0),
                environment.shadow_strength.clamp(0.0, 1.0),
                0.0,
            ),
            // Whether the scene depth can be read is known once the view is built.
            occlusion: Vec4::new(
                environment.ambient_occlusion.clamp(0.0, 1.0),
                environment.ambient_occlusion_radius.max(0.01),
                0.0,
                0.0,
            ),
            relief: {
                let (steps, sun_steps, far) = match quality.part(QualityPart::Ground) {
                    Detail::Ultra => (18.0, 7.0, 30.0),
                    _ => (14.0, 3.0, 14.0),
                };
                Vec4::new(steps, sun_steps, far, environment.relief.max(0.0))
            },
            seams: Vec4::new(
                environment.edge_blend.max(0.0),
                // Directions to look into, and steps along each.
                match quality.part(QualityPart::SoftEdges) {
                    Detail::Ultra => 16.0,
                    Detail::High => 8.0,
                    _ => 6.0,
                },
                match quality.part(QualityPart::SoftEdges) {
                    Detail::Ultra => 14.0,
                    Detail::High => 7.0,
                    _ => 5.0,
                },
                // Pixels that a meter takes up at a distance of one.
                camera.matrix(size.0 as f32 / size.1 as f32).y_axis.y * size.1 as f32 * 0.5,
            ),
            depth,
            water: water.map_or(Vec4::ZERO, |water| {
                Vec4::new(water.high.y, water.extra.y, water.extra.z, 1.0)
            }),
            water_area: water.map_or(Vec4::ZERO, |water| {
                Vec4::new(water.low.x, water.low.z, water.high.x, water.high.z)
            }),
            water_color: water.map_or(Vec4::ZERO, |water| water.color),
            water_deep: water.map_or(Vec4::ZERO, |water| water.deep),
            water_waves: water.map_or(Vec4::ZERO, |water| water.params),
            look: Vec4::new(
                environment.look.exposure.max(0.0),
                environment.look.contrast.max(0.0),
                environment.look.saturation.max(0.0),
                environment.look.temperature.clamp(-2.0, 2.0),
            ),
            look_glow: Vec4::new(
                environment.look.bloom.max(0.0),
                environment.look.bloom_threshold.clamp(0.0, 1.0),
                environment.look.vignette.clamp(0.0, 1.0),
                environment.look.fade.clamp(0.0, 1.0),
            ),
            look_grain: Vec4::new(
                environment.look.grain.clamp(0.0, 1.0),
                (!environment.look.is_plain()) as u32 as f32,
                (world.get_resource::<ArtStyle>() == Some(&ArtStyle::LowPoly)) as u32 as f32,
                0.0,
            ),
            sky_clouds: Vec4::new(
                skybox.clouds.clamp(0.0, 1.0),
                skybox.cloud_softness.clamp(0.0, 1.0),
                1.0 / skybox.cloud_size.max(0.05),
                skybox.cloud_speed,
            ),
            sky_light: skybox.cloud_color.truncate().extend(skybox.stars.max(0.0)),
            sky_shade: skybox.cloud_shade.truncate().extend(skybox.aurora.max(0.0)),
            sky_glow: skybox.glow.truncate().extend(skybox.glow_strength.max(0.0)),
            sky_more: Vec4::new(
                skybox.sun_size.max(0.0),
                skybox.moon as u32 as f32,
                // Looks into the clouds.
                match quality.part(QualityPart::Clouds) {
                    _ if quality.level == QualityLevel::Lowest => 1.0,
                    Detail::Off | Detail::Low => 3.0,
                    Detail::Medium => 5.0,
                    Detail::High => 8.0,
                    Detail::Ultra => 14.0,
                },
                match painted {
                    Some(_) => skybox.image_brightness.max(0.0),
                    None => 0.0,
                },
            ),
            sky_image: Vec4::new(
                skybox.image_turn / 360.0,
                // With a sky no place is clear, and alpha says what is light.
                (self.is_picture && !camera.sky) as u32 as f32,
                0.0,
                0.0,
            ),
            plants: {
                // Zoomed in, far plants look as large as near ones. Without
                // perspective there is no far and near.
                let zoom = match camera.projection {
                    Projection::Perspective { fov_y, .. } => PLANTS_VIEW / (fov_y * 0.5).tan(),
                    Projection::Orthographic { .. } => 0.0,
                };
                Vec4::new(quality.plants_reach() * zoom, 0.0, 0.0, 0.0)
            },
            detail: {
                let step = |part| match quality.part(part) {
                    Detail::Off | Detail::Low => 0.0,
                    Detail::Medium => 1.0,
                    Detail::High | Detail::Ultra => 2.0,
                };
                Vec4::new(
                    step(QualityPart::Water),
                    step(QualityPart::Snow),
                    quality.blades(),
                    0.0,
                )
            },
            trails: world
                .get_resource::<SnowTrails>()
                .and_then(SnowTrails::area)
                .map_or(Vec4::ZERO, |(center, size)| center.extend(size).extend(1.0)),
            presences,
            // Filled in by `light_sprites`.
            flat_light: Vec4::ZERO,
            flat_counts: Vec4::ZERO,
            flat_lights: [LightUniform::zeroed(); MAX_LIGHTS],
            around: match &self.around {
                Some(around) => around.sides.uniforms(),
                None => [Vec4::ZERO; around::SIDES],
            },
            mirror: [Vec4::ZERO; 3],
            light_above: above.extend(plain.is_some_and(|plain| !plain.film) as u32 as f32),
            light_below: below.extend(0.0),
            fog: match plain.map_or(FogShape::Usual, |plain| plain.fog) {
                FogShape::Usual => Vec4::ZERO,
                FogShape::Squared => Vec4::X,
                // Without any width, there would be no edge.
                FogShape::Between(near, far) => Vec4::new(2.0, near, far.max(near + 0.001), 0.0),
            }
            .with_w(plain.is_some() as u32 as f32),
            bounce_low: self.bounce.low,
            bounce_size: self.bounce.size,
            mirrored: plain
                .and_then(|plain| plain.mirrored)
                .map_or([Vec4::ZERO; 3], |colors| {
                    let mirror = self.sky.source.filter(|_| self.sky.is_mirror);
                    let (image, sky) = match (colors.picture, painted) {
                        (MirroredPicture::Image(image, light), _)
                            if mirror.is_some_and(|(index, _)| index == image.index) =>
                        {
                            (light, 0.0)
                        }
                        (MirroredPicture::Sky(light), Some(_)) => (0.0, light),
                        _ => (0.0, 0.0),
                    };
                    [
                        colors.above.extend(1.0),
                        colors.middle.extend(image),
                        colors.below.extend(sky),
                    ]
                }),
            lens: Vec4::new(
                environment.look.blur.clamp(0.0, 1.0),
                environment.look.focus.max(0.0),
                environment.look.adaptation.clamp(0.0, 1.0),
                0.0,
            ),
            air: Vec4::new(
                environment.air_light.max(0.0) * AIR,
                match quality.level {
                    QualityLevel::Lowest | QualityLevel::Low => 12.0,
                    QualityLevel::Medium => 18.0,
                    QualityLevel::High => 28.0,
                    _ => 44.0,
                },
                0.0,
                0.0,
            ),
            pixels: Vec4::ZERO,
        }
    }

    /// Adds the lights of a flat game to what the shaders of a camera get.
    pub(super) fn light_sprites(
        &self,
        globals: &mut Globals,
        flat: &Lights2d,
        (camera, transform): (&Camera, Mat4),
        size: (u32, u32),
        view: usize,
    ) {
        let position = transform.w_axis.truncate();
        let half = match camera.projection {
            Projection::Orthographic { height, .. } => height * 0.5,
            // Looks at the flat world from the side.
            Projection::Perspective { fov_y, .. } => {
                (position.z.abs() * (fov_y * 0.5).tan()).clamp(5.0, 100.0)
            }
        };
        let reach = half * (size.0 as f32 / size.1.max(1) as f32).hypot(1.0);
        let mut kept = self.kept_rays.lock().expect("no one stopped halfway");
        let shown = flat.seen_from(position.truncate(), reach, &mut kept);
        let row = view * MAX_LIGHTS;
        globals.flat_light = shown.ambient;
        globals.flat_counts = Vec4::new(shown.count as f32, row as f32, 0.0, 0.0);
        globals.flat_lights = shown.lights;
        if shown.rays.is_empty() {
            return;
        }
        let mut target = self.flat_rays.as_image_copy();
        target.origin.y = row as u32;
        self.queue.write_texture(
            target,
            bytemuck::cast_slice(&shown.rays),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some((RAYS * size_of::<Vec4>()) as u32),
                rows_per_image: None,
            },
            extent((RAYS as u32, (shown.rays.len() / RAYS) as u32)),
        );
    }
}
