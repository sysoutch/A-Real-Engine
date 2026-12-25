//! Pictures of 3D scenes with a see-through background, for 2D games.

use real_engine::prelude::*;
use real_engine::render::Renderer;

/// What this camera sees, without a background. The camera's `clear` color is
/// changed for it.
///
/// The scene is drawn before black and before white: what differs between the
/// two is see-through, so grass and leaves keep their fine edges.
pub fn cut_out(
    renderer: &mut Renderer,
    world: &mut World,
    camera: Entity,
    (width, height): (u32, u32),
) -> image::RgbaImage {
    let mut shot = |shade: f32| {
        let mut view = world.get_mut::<Camera>(camera).expect("this is no camera");
        view.clear = Some(Vec4::new(shade, shade, shade, 1.0));
        let shot = renderer.capture(world, width, height);
        shot.expect("could not read the picture back").rgba
    };
    let (dark, bright) = (shot(0.0), shot(1.0));
    let mut picture = image::RgbaImage::new(width, height);
    let pairs = dark.chunks_exact(4).zip(bright.chunks_exact(4));
    for (pixel, (dark, bright)) in picture.pixels_mut().zip(pairs) {
        let through = (0..3).map(|part| bright[part].saturating_sub(dark[part]));
        let alpha = 255 - through.max().unwrap_or(0);
        let whole = |part: usize| (dark[part] as u32 * 255 / alpha.max(1) as u32).min(255) as u8;
        pixel.0 = [whole(0), whole(1), whole(2), alpha];
    }
    picture
}

/// Which way everything in the picture faces, for `Light2d`: a normal map that
/// belongs to what [`cut_out`] gives, at half of its size.
///
/// The scene is lit from four sides, one after the other, with everything
/// painted white. How bright a place is each time tells where it faces. The
/// sides are those of the picture, wherever the camera looks from.
pub fn normals(
    renderer: &mut Renderer,
    world: &mut World,
    camera: Entity,
    (width, height): (u32, u32),
) -> image::RgbaImage {
    let size = ((width / 2).max(1), (height / 2).max(1));
    let environment = world.resource::<Environment>().clone();
    let mut kept = Vec::new();
    let mut materials = std::collections::HashSet::new();
    let mut parts = world.query::<&MeshRenderer>();
    materials.extend(parts.iter(world).map(|part| part.material));
    let leaves = white_leaves(world, &materials);
    let mut all = world.resource_mut::<Assets<Material>>();
    for handle in materials {
        let Some(material) = all.get_mut(handle) else {
            continue;
        };
        let mut white = Material {
            normal_texture: material.normal_texture,
            double_sided: material.double_sided,
            ..Material::lit(Vec4::ONE).metallic_roughness(0.0, 1.0)
        };
        // What has holes keeps them, and what sways goes on.
        if let Some(texture) = leaves.get(&handle) {
            white.texture = Some(*texture);
            white.transparency = material.transparency;
            white.color2 = material.color2;
            white.uv = material.uv;
            white.uv_slant = material.uv_slant;
        }
        kept.push((handle, std::mem::replace(material, white)));
    }
    let mut lights = world.query_filtered::<Entity, With<DirectionalLight>>();
    let lights: Vec<Entity> = lights.iter(world).collect();
    let lights: Vec<_> = lights
        .into_iter()
        .map(|light| {
            let shown = *world.get::<DirectionalLight>(light).unwrap();
            world.entity_mut(light).remove::<DirectionalLight>();
            (light, shown)
        })
        .collect();
    let mut dark = world.resource_mut::<Environment>();
    dark.ambient = 0.0;
    dark.ambient_occlusion = 0.0;
    dark.fog_density = 0.0;
    dark.look = Look::default();
    let seen_from = world.get::<GlobalTransform>(camera);
    let seen_from = seen_from.map_or(Quat::IDENTITY, |place| {
        place.0.to_scale_rotation_translation().1
    });
    let sides = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y].map(|side| {
        let up = if side.y == 0.0 { Vec3::Y } else { Vec3::Z };
        let place = Transform::from_translation(seen_from * side);
        let place = place.looking_at(Vec3::ZERO, seen_from * up);
        let lamp = world
            .spawn((
                DirectionalLight {
                    color: Vec3::ONE,
                    intensity: 1.0,
                    shadows: false,
                },
                place,
                GlobalTransform(place.matrix()),
            ))
            .id();
        let mut view = world.get_mut::<Camera>(camera).expect("this is no camera");
        view.clear = Some(Vec4::new(0.0, 0.0, 0.0, 1.0));
        let shot = renderer.capture(world, size.0, size.1);
        world.despawn(lamp);
        let shot = shot.expect("could not read the picture back").rgba;
        let light = |pixel: &[u8]| srgb(pixel[1] as f32 / 255.0, 0.0, 0.0).x;
        shot.chunks_exact(4).map(light).collect::<Vec<f32>>()
    });
    *world.resource_mut::<Environment>() = environment;
    let mut all = world.resource_mut::<Assets<Material>>();
    for (handle, material) in kept {
        *all.get_mut(handle).unwrap() = material;
    }
    for (light, shown) in lights {
        world.entity_mut(light).insert(shown);
    }
    // What faces a light fully is as bright as anything gets.
    let mut brightest: Vec<f32> = sides.iter().flatten().copied().collect();
    brightest.sort_by(f32::total_cmp);
    let full = brightest[brightest.len() * 999 / 1000].max(0.01);
    image::RgbaImage::from_fn(size.0, size.1, |x, y| {
        let at = (y * size.0 + x) as usize;
        let across = (sides[0][at] - sides[1][at]) / full;
        let up = (sides[2][at] - sides[3][at]) / full;
        let flat = Vec2::new(across, up).clamp_length_max(0.98);
        let out = (1.0 - flat.length_squared()).sqrt();
        let byte = |part: f32| ((part * 0.5 + 0.5) * 255.0).round() as u8;
        image::Rgba([byte(flat.x), byte(flat.y), byte(out), 255])
    })
}

/// For materials that cut holes with their picture, the same picture in white.
fn white_leaves(
    world: &mut World,
    materials: &std::collections::HashSet<Handle<Material>>,
) -> std::collections::HashMap<Handle<Material>, Handle<Image>> {
    let known = world.resource::<Assets<Material>>();
    let cut = materials.iter().filter_map(|handle| {
        let material = known.get(*handle)?;
        let is_cut = matches!(material.transparency, Transparency::Cutout(_));
        Some((*handle, material.texture.filter(|_| is_cut)?))
    });
    let cut: Vec<_> = cut.collect();
    let mut images = world.resource_mut::<Assets<Image>>();
    let mut white = |texture: Handle<Image>| {
        let version = images.version(texture)?;
        // Made once, however many pictures follow.
        let name = format!("white {texture:?} {version}");
        if let Some(known) = images.find(&name) {
            return Some(known);
        }
        let mut image = images.get(texture)?.clone();
        for pixel in image.rgba.chunks_exact_mut(4) {
            pixel[..3].fill(255);
        }
        Some(images.add_named(name, image))
    };
    let white = cut
        .into_iter()
        .filter_map(|(material, texture)| Some((material, white(texture)?)));
    white.collect()
}
