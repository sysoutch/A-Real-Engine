//! What is below a foot, read from what is shown there.

use std::collections::HashMap;

use real_engine::prelude::*;
use real_engine::render::{Road, Surface};
use real_engine::transform::{world_matrix, Generated};
use real_paths::{plain_color, PathPart, Pathway};
use real_physics::{Dimension, Physics, PhysicsFilter};
use real_props::Topping;
use real_terrain::Layer;

use super::Print;

/// How ground takes a foot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StepGround {
    Snow,
    Ice,
    Sand,
    Earth,
    Grass,
    /// Stone, wood, metal: no dust and no prints, unless the feet are wet.
    Hard,
    Water,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Below {
    pub entity: Entity,
    pub kind: StepGround,
    /// Linear.
    pub color: Vec3,
    pub point: Vec3,
    pub normal: Vec3,
    /// Snow that trails can be pressed into.
    pub deep: bool,
}

/// How far above and below the foot the ground may be.
const ABOVE: f32 = 0.3;
const UNDER: f32 = 0.45;
/// Feet get wet down to here. Deeper down nobody walks.
const DEEP: f32 = 1.1;

/// A box around a mesh, unless it is no ground.
type Around = Option<(Vec3, Vec3)>;

/// Those of meshes in their own space, and the version they belong to.
#[derive(Default)]
pub(crate) struct Boxes(HashMap<Handle<Mesh>, (u64, Around)>);

impl Boxes {
    fn around(&mut self, meshes: &Assets<Mesh>, handle: Handle<Mesh>) -> Around {
        let version = meshes.version(handle)?;
        if let Some((known, around)) = self.0.get(&handle) {
            if *known == version {
                return *around;
            }
        }
        let mesh = meshes.get(handle)?;
        // Characters are no ground.
        let is_ground = mesh.skin.is_none() && !mesh.vertices.is_empty();
        let around = is_ground.then(|| {
            let places = || mesh.vertices.iter().map(|it| Vec3::from(it.position));
            let low = places().fold(Vec3::INFINITY, Vec3::min);
            (low, places().fold(Vec3::NEG_INFINITY, Vec3::max))
        });
        self.0.insert(handle, (version, around));
        around
    }
}

fn is_part_of(world: &World, mut entity: Entity, whole: Entity) -> bool {
    loop {
        if entity == whole {
            return true;
        }
        match world.get::<ChildOf>(entity) {
            Some(parent) => entity = parent.parent(),
            None => return false,
        }
    }
}

struct Hit {
    entity: Entity,
    material: Handle<Material>,
    far: f32,
    normal: Vec3,
    uv: Vec2,
    tint: Vec3,
}

/// The highest surface around a foot, water included.
pub(crate) fn below(
    world: &mut World,
    boxes: &mut Boxes,
    foot: Vec3,
    walker: Entity,
) -> Option<Below> {
    let mut shown =
        world.query_filtered::<(Entity, &MeshRenderer, Option<&LowPoly>), Without<Print>>();
    let meshes = world.resource::<Assets<Mesh>>();
    let materials = world.resource::<Assets<Material>>();
    let low_poly = world.get_resource::<ArtStyle>() == Some(&ArtStyle::LowPoly);
    let simple = world.get_resource::<SimpleMeshes>();
    let (from, to) = (foot + Vec3::Y * ABOVE, foot - Vec3::Y * UNDER);
    let mut best: Option<Hit> = None;
    let mut water: Option<(Entity, f32, Vec3)> = None;
    for (entity, renderer, low) in shown.iter(world) {
        let Some(material) = materials.get(renderer.material) else {
            continue;
        };
        let is_water = material.surface == Surface::Water;
        if material.surface == Surface::Grass
            || (!is_water && material.transparency != Transparency::None)
        {
            continue;
        }
        let Some((least, most)) = boxes.around(meshes, renderer.mesh) else {
            continue;
        };
        let matrix = world_matrix(world, entity);
        if matrix.determinant().abs() < 1e-9 {
            continue;
        }
        let inverse = matrix.inverse();
        if is_water {
            let at = inverse.transform_point3(foot);
            let inside = at.x >= least.x && at.x <= most.x && at.z >= least.z && at.z <= most.z;
            let level = matrix
                .transform_point3(at.with_y(most.y.min(0.0).max(least.y)))
                .y;
            if inside && level > foot.y + 0.03 && level < foot.y + DEEP {
                water = Some((entity, level, material.color.truncate()));
            }
            continue;
        }
        let (start, end) = (inverse.transform_point3(from), inverse.transform_point3(to));
        let (small, large) = (start.min(end), start.max(end));
        let room = Vec3::splat(0.01);
        if small.cmpgt(most + room).any() || large.cmplt(least - room).any() {
            continue;
        }
        if is_part_of(world, entity, walker) {
            continue;
        }
        // Feet stand on what is shown in this look.
        let (mesh, look) = match low.filter(|_| low_poly) {
            Some(low) => (low.mesh, low.material),
            None => {
                let simple = simple.filter(|_| low_poly);
                let mesh = simple.and_then(|simple| simple.get(renderer.mesh));
                (mesh.unwrap_or(renderer.mesh), renderer.material)
            }
        };
        let Some(mesh) = meshes.get(mesh) else {
            continue;
        };
        let way = end - start;
        for three in mesh.indices.as_chunks::<3>().0 {
            let [a, b, c] = [0, 1, 2].map(|corner| &mesh.vertices[three[corner] as usize]);
            let at = |vertex: &real_engine::render::Vertex| Vec3::from(vertex.position);
            let (side, other) = (at(b) - at(a), at(c) - at(a));
            let across = way.cross(other);
            let size = side.dot(across);
            if size.abs() < 1e-12 {
                continue;
            }
            let off = start - at(a);
            let u = off.dot(across) / size;
            let turned = off.cross(side);
            let v = way.dot(turned) / size;
            let far = other.dot(turned) / size;
            if u < 0.0 || v < 0.0 || u + v > 1.0 || !(0.0..=1.0).contains(&far) {
                continue;
            }
            if best.as_ref().is_some_and(|best| best.far <= far) {
                continue;
            }
            let normal = inverse.transpose().transform_vector3(side.cross(other));
            let normal = normal.normalize_or(Vec3::Y);
            let mix = |a: Vec2, b: Vec2, c: Vec2| a * (1.0 - u - v) + b * u + c * v;
            let color = |vertex: &real_engine::render::Vertex| {
                let [r, g, b, _] = vertex.color;
                Vec3::new(r as f32, g as f32, b as f32) / 255.0
            };
            best = Some(Hit {
                entity,
                material: look,
                far,
                normal: if normal.y < 0.0 { -normal } else { normal },
                uv: mix(a.uv.into(), b.uv.into(), c.uv.into()),
                tint: color(a) * (1.0 - u - v) + color(b) * u + color(c) * v,
            });
        }
    }
    if let Some((entity, level, color)) = water {
        return Some(Below {
            entity,
            kind: StepGround::Water,
            color,
            point: foot.with_y(level),
            normal: Vec3::Y,
            deep: false,
        });
    }
    let hit = best.filter(|hit| hit.normal.y > 0.4)?;
    let point = from.lerp(to, hit.far);
    let (kind, color) = match world.get::<PathPart>(hit.entity) {
        Some(_) => {
            let path = world.get::<ChildOf>(hit.entity)?.parent();
            let path = world.get::<Pathway>(path)?;
            (of_road(path.surface), plain_color(path))
        }
        None => what(world, &hit, point)?,
    };
    let materials = world.resource::<Assets<Material>>();
    let material = materials.get(hit.material);
    let deep = material.is_some_and(|material| material.surface == Surface::SnowIce);
    // What the engine makes anew all the time holds no prints for long.
    let entity = match world.get::<Generated>(hit.entity) {
        Some(_) => world.get::<ChildOf>(hit.entity).map(ChildOf::parent),
        None => None,
    };
    Some(Below {
        entity: entity.unwrap_or(hit.entity),
        kind,
        color,
        point,
        normal: hit.normal,
        deep,
    })
}

fn of_road(road: Road) -> StepGround {
    match road {
        Road::Earth => StepGround::Earth,
        Road::Sand | Road::Gravel => StepGround::Sand,
        Road::Snow => StepGround::Snow,
        Road::Ice => StepGround::Ice,
        Road::Concrete | Road::Asphalt | Road::Cobblestones => StepGround::Hard,
    }
}

fn of_topping(topping: Topping) -> StepGround {
    match topping {
        Topping::Grass | Topping::Moss => StepGround::Grass,
        Topping::Snow => StepGround::Snow,
        Topping::Sand => StepGround::Sand,
        Topping::Earth | Topping::Leaves => StepGround::Earth,
        Topping::Ice => StepGround::Ice,
        Topping::Bare | Topping::Slabs | Topping::Planks | Topping::Lava => StepGround::Hard,
    }
}

fn what(world: &mut World, hit: &Hit, point: Vec3) -> Option<(StepGround, Vec3)> {
    let material = world.resource::<Assets<Material>>().get(hit.material)?;
    let images = world.resource::<Assets<Image>>();
    let picture = material.texture.and_then(|image| images.get(image));
    let picture = picture.and_then(|image| pixel(image, hit.uv));
    let color = material.color.truncate();
    let seen = color * hit.tint * picture.map_or(Vec3::ONE, |pixel| pixel.truncate());
    if let Some(topping) = real_props::ground_of(world, hit.entity) {
        return Some((of_topping(topping), seen));
    }
    Some(match material.surface {
        // Little snow on it is ice with some white in it.
        Surface::SnowIce if material.params.x < 0.35 => {
            (StepGround::Ice, material.color2.truncate().lerp(color, 0.5))
        }
        Surface::SnowIce => (StepGround::Snow, color),
        Surface::Terrain => {
            let (grass, sand) = (color, material.emissive);
            let earth = material.extra.truncate();
            let (beach, steep) = (material.params.z, material.params.w);
            let layer = real_terrain::layer_at(world, point).unwrap_or_default();
            match layer {
                Layer::Sand => (StepGround::Sand, sand),
                Layer::Earth => (StepGround::Earth, earth),
                Layer::Rock => (StepGround::Hard, seen),
                Layer::Grass => (StepGround::Grass, grass),
                _ if point.y < beach => (StepGround::Sand, sand),
                _ if hit.normal.y < steep => (StepGround::Hard, seen),
                _ => (StepGround::Grass, grass),
            }
        }
        Surface::Ground => {
            let is_turf = match picture {
                // As the shader decides it.
                Some(_) => seen.y > seen.x * 0.59 && seen.y > seen.z * 1.25,
                None => material.params.w < 0.6 && material.emissive == Vec3::ZERO,
            };
            let laid = picture.is_none_or(|pixel| pixel.w > 0.5);
            let road = Road::from_number(material.extra.w).filter(|_| laid);
            // The green of sand is large too: it is yellow.
            if is_turf && seen.y > seen.x {
                (StepGround::Grass, seen)
            } else if let Some(road) = road.filter(|road| *road != Road::Earth) {
                let path = Pathway {
                    surface: road,
                    ..Pathway::default()
                };
                (of_road(road), plain_color(&path))
            } else {
                let bare = material.color2.truncate();
                let color = if picture.is_some() || is_dark(color) {
                    seen
                } else {
                    bare
                };
                // Earth is never blue. This is asphalt or stone.
                let kind = match color.z > color.x * 1.1 {
                    true => StepGround::Hard,
                    false => loose(color),
                };
                (kind, color)
            }
        }
        _ => {
            let is_rough = material.params.y > 0.8 && material.params.x < 0.1;
            let is_plain = picture.is_none() && material.normal_texture.is_none();
            // As the toppings of things that were saved as models.
            let kind = match loose(seen) {
                _ if !(is_rough && is_plain) => StepGround::Hard,
                StepGround::Sand => StepGround::Sand,
                _ if seen.y > seen.x * 1.3 && seen.y > seen.z * 2.0 => StepGround::Grass,
                _ if seen.min_element() > 0.45 && seen.z > seen.x * 1.05 => StepGround::Snow,
                _ => StepGround::Hard,
            };
            (kind, seen)
        }
    })
}

/// Ashes, which are the turf of a hot place.
fn is_dark(color: Vec3) -> bool {
    color.max_element() < 0.1 && color.max_element() < color.min_element() * 1.6
}

/// Sand or earth, by its color.
fn loose(color: Vec3) -> StepGround {
    match color.x > 0.3 && color.x > color.z * 1.4 && color.y > color.x * 0.6 {
        true => StepGround::Sand,
        false => StepGround::Earth,
    }
}

/// The linear color of an image, repeated like on a model.
fn pixel(image: &Image, uv: Vec2) -> Option<Vec4> {
    if image.is_empty() || !uv.is_finite() {
        return None;
    }
    let at = |part: f32, size: u32| ((part.rem_euclid(1.0) * size as f32) as u32).min(size - 1);
    let (x, y) = (at(uv.x, image.width), at(uv.y, image.height));
    let first = ((y * image.width + x) * 4) as usize;
    let [r, g, b, a] = image.rgba.get(first..first + 4)?.try_into().ok()?;
    let part = |byte: u8| byte as f32 / 255.0;
    Some(real_engine::render::srgb(part(r), part(g), part(b)).with_w(part(a)))
}

/// The same for a 2D game: what a foot stands on, and the color a little below
/// its surface.
pub(super) fn below_2d(world: &mut World, foot: Vec3, walker: Entity) -> Option<Below> {
    let mut sprites = world.query::<(Entity, &Sprite)>();
    let filter = PhysicsFilter::default().excluding(walker);
    let physics = world.get_resource::<Physics>()?;
    let from = foot + Vec3::Y * 0.15;
    let hit = physics.raycast(Dimension::D2, from, -Vec3::Y, 0.45, filter)?;
    let under = (hit.point - Vec3::Y * 0.12).with_z(0.0);
    let mut seen: Option<(bool, f32, Vec3)> = None;
    let images = world.get_resource::<Assets<Image>>();
    for (entity, sprite) in sprites.iter(world) {
        let matrix = world_matrix(world, entity);
        if matrix.determinant().abs() < 1e-9 {
            continue;
        }
        let at = matrix.inverse().transform_point3(under).truncate();
        let part = at / sprite.size.max(Vec2::splat(1e-4)) + 0.5;
        if part.cmplt(Vec2::ZERO).any() || part.cmpgt(Vec2::ONE).any() {
            continue;
        }
        if is_part_of(world, entity, walker) {
            continue;
        }
        let corner = Vec2::new(sprite.region.x, sprite.region.y);
        let end = Vec2::new(sprite.region.z, sprite.region.w);
        let uv = corner + (end - corner) * Vec2::new(part.x, 1.0 - part.y);
        let image = sprite.image.and_then(|image| images?.get(image));
        let own = image.map_or(Some(Vec4::ONE), |image| pixel(image, uv));
        let Some(own) = own.filter(|own| own.w * sprite.color.w > 0.5) else {
            continue;
        };
        // What it stands on counts first, then what is in front.
        let is_it = is_part_of(world, entity, hit.entity);
        let front = matrix.w_axis.z;
        if seen.is_none_or(|(was, before, _)| (is_it, front) > (was, before)) {
            seen = Some((is_it, front, own.truncate() * sprite.color.truncate()));
        }
    }
    let seen = seen.map(|(.., color)| color);
    let (kind, color) = seen.map_or((StepGround::Hard, Vec3::splat(0.4)), |color| {
        let gray = color.max_element() < color.min_element() * 1.35;
        let kind = match color {
            _ if color.min_element() > 0.6 => StepGround::Snow,
            _ if gray => StepGround::Hard,
            _ if color.z > color.x * 1.3 => StepGround::Ice,
            _ if color.y > color.x * 1.05 => StepGround::Grass,
            _ => loose(color),
        };
        (kind, color)
    });
    Some(Below {
        entity: hit.entity,
        kind,
        color,
        point: hit.point.with_z(foot.z),
        normal: Vec3::Y,
        deep: false,
    })
}
