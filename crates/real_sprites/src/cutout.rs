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
    let pairs = dark
        .as_chunks::<4>()
        .0
        .iter()
        .zip(bright.as_chunks::<4>().0);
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
/// sides are those of the picture, wherever the camera looks from. Sprites and
/// tiles tell where their own normal maps face.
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
    let flat = flat_normals(renderer, world, camera, size);
    // Without any light for them, sprites are black here.
    let dark = world.spawn(Light2d {
        kind: Light2dKind::Surroundings,
        intensity: 0.0,
        ..Default::default()
    });
    let dark = dark.id();
    let lamps = remove_lights_2d(world, dark);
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
        let lit = brightness(renderer, world, camera, size);
        world.despawn(lamp);
        lit
    });
    world.despawn(dark);
    put_lights_2d(world, lamps);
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
        let own = flat.as_ref().map_or(Vec2::ZERO, |flat| flat[at]);
        let aside = (Vec2::new(across, up) + own).clamp_length_max(0.98);
        let out = (1.0 - aside.length_squared()).sqrt();
        let byte = |part: f32| ((part * 0.5 + 0.5) * 255.0).round() as u8;
        image::Rgba([byte(aside.x), byte(aside.y), byte(out), 255])
    })
}

/// Paints how far everything is toward the camera as a gray. The curve is the opposite of
/// the one for screens, so that the picture has even steps.
const DEPTH_SHADER: &str = "value toward: vec3 = (0, 0, 1);
value deep: f32 = 1.0;
fn surface(at: Place, look: Look) -> Look {
    var out = look;
    let near = clamp(dot(at.world, toward) / deep + 0.5, 0.02, 1.0);
    let light = select(near / 12.92, pow((near + 0.055) / 1.055, 2.4), near > 0.04045);
    out.color = vec3<f32>(light);
    return out;
}
";

/// How far everything is toward the camera, for pictures from all around: from 1, where
/// nothing is, up to 255. In between are `deep` meters, with the origin of the world in the
/// middle. It has half of the size, as [`normals`] have. 0 is where nothing is. Sprites and
/// tiles are flat and count as nothing.
pub fn depth(
    renderer: &mut Renderer,
    world: &mut World,
    camera: Entity,
    (width, height): (u32, u32),
    deep: f32,
) -> image::GrayImage {
    let size = ((width / 2).max(1), (height / 2).max(1));
    let mut shaders = world.resource_mut::<Assets<Shader>>();
    let shader = shaders
        .find(DEPTH_SHADER)
        .unwrap_or_else(|| shaders.add_named(DEPTH_SHADER, Shader::new(DEPTH_SHADER)));
    let toward = world.get::<GlobalTransform>(camera);
    let toward = toward.map_or(Vec3::Z, |place| place.0.z_axis.truncate().normalize());
    let mut parts = world.query::<&MeshRenderer>();
    let used: std::collections::HashSet<_> = parts.iter(world).map(|part| part.material).collect();
    let mut all = world.resource_mut::<Assets<Material>>();
    let mut kept = Vec::new();
    for handle in used {
        let Some(material) = all.get_mut(handle) else {
            continue;
        };
        let mut gray = Material {
            texture: material.texture,
            transparency: material.transparency,
            double_sided: material.double_sided,
            color2: material.color2,
            uv: material.uv,
            uv_slant: material.uv_slant,
            unlit: true,
            shader: Some(shader),
            ..Material::lit(Vec4::ONE)
        };
        gray.values
            .insert("toward".into(), ShaderValue::new(&toward.to_array()));
        gray.values.insert("deep".into(), ShaderValue::new(&[deep]));
        kept.push((handle, std::mem::replace(material, gray)));
    }
    let environment = world.resource::<Environment>().clone();
    let mut even = world.resource_mut::<Environment>();
    even.fog_density = 0.0;
    even.look = Look::default();
    let mut flat = Vec::new();
    for (entity, mut sprite) in world.query::<(Entity, &mut Sprite)>().iter_mut(world) {
        flat.push((entity, sprite.color));
        sprite.color.w = 0.0;
    }
    let picture = cut_out(renderer, world, camera, size);
    for (entity, color) in flat {
        if let Some(mut sprite) = world.get_mut::<Sprite>(entity) {
            sprite.color = color;
        }
    }
    *world.resource_mut::<Environment>() = environment;
    let mut all = world.resource_mut::<Assets<Material>>();
    for (handle, material) in kept {
        *all.get_mut(handle).unwrap() = material;
    }
    image::GrayImage::from_fn(size.0, size.1, |x, y| {
        let [_, gray, _, alpha] = picture.get_pixel(x, y).0;
        // At an edge, what is behind it is mixed in.
        image::Luma([if alpha > 250 { gray.max(1) } else { 0 }])
    })
}

/// How bright every pixel is before black.
fn brightness(
    renderer: &mut Renderer,
    world: &mut World,
    camera: Entity,
    size: (u32, u32),
) -> Vec<f32> {
    let mut view = world.get_mut::<Camera>(camera).expect("this is no camera");
    view.clear = Some(Vec4::new(0.0, 0.0, 0.0, 1.0));
    let shot = renderer.capture(world, size.0, size.1);
    let shot = shot.expect("could not read the picture back").rgba;
    let light = |pixel: &[u8; 4]| srgb(pixel[1] as f32 / 255.0, 0.0, 0.0).x;
    shot.as_chunks::<4>().0.iter().map(light).collect()
}

fn remove_lights_2d(world: &mut World, but: Entity) -> Vec<(Entity, Light2d)> {
    let mut lamps = world.query::<(Entity, &Light2d)>();
    let lamps = lamps.iter(world).map(|(entity, lamp)| (entity, *lamp));
    let lamps: Vec<_> = lamps.filter(|(entity, _)| *entity != but).collect();
    for (entity, _) in &lamps {
        world.entity_mut(*entity).remove::<Light2d>();
    }
    lamps
}

fn put_lights_2d(world: &mut World, lamps: Vec<(Entity, Light2d)>) {
    for (entity, lamp) in lamps {
        world.entity_mut(entity).insert(lamp);
    }
}

/// So much brighter are sprites that face a light than flat ones, see
/// `light_on_sprite` in the shaders.
const FACING: f32 = 1.35;

/// Where sprites and tiles with a normal map of their own face, to the right and
/// up. Nothing if there are none.
fn flat_normals(
    renderer: &mut Renderer,
    world: &mut World,
    camera: Entity,
    size: (u32, u32),
) -> Option<Vec<Vec2>> {
    let known: Vec<_> = world.resource::<NormalImages>().images().collect();
    if known.is_empty() {
        return None;
    }
    // Their colors would change how much light comes back.
    let mut images = world.resource_mut::<Assets<Image>>();
    let mut colored = Vec::new();
    for handle in known {
        let Some(image) = images.get(handle) else {
            continue;
        };
        let mut white = image.clone();
        for pixel in white.rgba.as_chunks_mut::<4>().0 {
            pixel[..3].fill(255);
        }
        colored.push((handle, image.clone()));
        images.set(handle, white);
    }
    let mut tints = Vec::new();
    for (entity, mut sprite) in world.query::<(Entity, &mut Sprite)>().iter_mut(world) {
        tints.push((entity, sprite.color));
        sprite.color = Vec4::ONE.with_w(sprite.color.w);
    }
    let sun = world.spawn(Light2d {
        kind: Light2dKind::Sun,
        intensity: 1.0 / FACING,
        height: 0.0,
        layers: f32::MAX,
        shadows: 0.0,
        ..Default::default()
    });
    let sun = sun.id();
    let lamps = remove_lights_2d(world, sun);
    let sides = [Vec3::X, Vec3::NEG_X, Vec3::Y, Vec3::NEG_Y].map(|side| {
        // A sun shines down, seen from itself.
        let place = Transform {
            rotation: Quat::from_rotation_z(side.y.atan2(side.x) - std::f32::consts::FRAC_PI_2),
            ..Default::default()
        };
        world
            .entity_mut(sun)
            .insert((place, GlobalTransform(place.matrix())));
        brightness(renderer, world, camera, size)
    });
    world.despawn(sun);
    put_lights_2d(world, lamps);
    for (entity, tint) in tints {
        if let Some(mut sprite) = world.get_mut::<Sprite>(entity) {
            sprite.color = tint;
        }
    }
    let mut images = world.resource_mut::<Assets<Image>>();
    for (handle, image) in colored {
        images.set(handle, image);
    }
    let all = 0..sides[0].len();
    let faces = |at| Vec2::new(sides[0][at] - sides[1][at], sides[2][at] - sides[3][at]);
    Some(all.map(faces).collect())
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
        for pixel in image.rgba.as_chunks_mut::<4>().0 {
            pixel[..3].fill(255);
        }
        Some(images.add_named(name, image))
    };
    let white = cut
        .into_iter()
        .filter_map(|(material, texture)| Some((material, white(texture)?)));
    white.collect()
}
