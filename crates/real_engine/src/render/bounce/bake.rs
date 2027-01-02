//! Finds out bounced light, on the processor. Each place of the grid looks into many
//! directions and adds up what it sees there: the sky, or a surface with the light of
//! the sun and of lamps on it. Then again with the light of the time before, which is
//! one more bounce.

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use glam::{Mat3, Quat, Vec2, Vec3, Vec4};

use super::rays::{Boxes, Hit, Triangle};
use super::{BouncedLight, LightGrid, Place, AXES, DIRECTIONS};
use crate::assets::Assets;
use crate::render::{
    DirectionalLight, Environment, Image, Material, Mesh, MeshRenderer, PointLight, SpotCone,
    Surface, Transparency,
};
use crate::transform::GlobalTransform;

/// How exactly bounced light is found out.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bake {
    /// Directions that each place looks into. Fewer make spots.
    pub rays: u32,
    /// How often light goes on after it met something.
    pub bounces: u32,
}

impl Bake {
    /// For a first look.
    pub const QUICK: Self = Self {
        rays: 256,
        bounces: 2,
    };
}

impl Default for Bake {
    fn default() -> Self {
        Self {
            rays: 8192,
            bounces: 5,
        }
    }
}

/// How far it is, for whoever waits, and a way to stop it.
#[derive(Debug, Default)]
pub struct Progress {
    /// Out of 1000.
    done: AtomicU32,
    stop: AtomicBool,
}

impl Progress {
    /// From 0 to 1.
    pub fn done(&self) -> f32 {
        self.done.load(Ordering::Relaxed) as f32 / 1000.0
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

/// Images are looked at this small. A ray stands for a wide view.
const IMAGE_SIDE: usize = 64;
/// Bounces before the last one need fewer rays.
const EARLY: u32 = 4;
const FAR: f32 = 1e6;
/// Lets rays start a little off what they start from.
const OFF: f32 = 1e-3;
/// A place that sees the back of so many triangles is inside of something.
const INSIDE: f32 = 0.25;

struct Picture {
    size: [usize; 2],
    pixels: Vec<Vec4>,
}

impl Picture {
    fn new(image: &Image, color: bool) -> Self {
        let whole = [image.width as usize, image.height as usize];
        let size = whole.map(|side| side.clamp(1, IMAGE_SIDE));
        let mut pixels = Vec::with_capacity(size[0] * size[1]);
        let light = |byte: u8| match color {
            true => (byte as f32 / 255.0).powf(2.2),
            false => byte as f32 / 255.0,
        };
        for y in 0..size[1] {
            for x in 0..size[0] {
                let part = |at: usize, side: usize| {
                    let (from, to) = (
                        at * whole[side] / size[side],
                        (at + 1) * whole[side] / size[side],
                    );
                    // A few of them stand for all.
                    (from..to).step_by(((to - from) / 8).max(1))
                };
                let (mut sum, mut count) = (Vec4::ZERO, 0.0);
                for row in part(y, 1) {
                    for column in part(x, 0) {
                        let at = (row * whole[0] + column) * 4;
                        if let Some(&[r, g, b, a]) = image.rgba.get(at..at + 4) {
                            sum += Vec4::new(light(r), light(g), light(b), a as f32 / 255.0);
                            count += 1.0;
                        }
                    }
                }
                pixels.push(if count > 0.0 { sum / count } else { Vec4::ONE });
            }
        }
        Self { size, pixels }
    }

    fn look(&self, uv: Vec2) -> Vec4 {
        let at = |part: f32, side: usize| {
            ((part.rem_euclid(1.0) * self.size[side] as f32) as usize).min(self.size[side] - 1)
        };
        self.pixels[at(uv.y, 1) * self.size[0] + at(uv.x, 0)]
    }
}

struct Paint {
    color: Vec4,
    texture: Option<usize>,
    glow: Vec3,
    glow_texture: Option<usize>,
    uv: Vec4,
    slant: Vec2,
    cutout: f32,
    double_sided: bool,
}

struct Face {
    normals: [Vec3; 3],
    uvs: [Vec2; 3],
    color: Vec4,
    paint: usize,
}

struct Lamp {
    light: PointLight,
    place: Vec3,
    cone: Option<(Vec3, f32, f32)>,
}

/// Everything that light bounces off, taken out of a world, so that it can be worked
/// on elsewhere while the world goes on.
pub struct BounceScene {
    boxes: Boxes,
    faces: Vec<Face>,
    paints: Vec<Paint>,
    pictures: Vec<Picture>,
    /// Towards it, and its light.
    sun: Option<(Vec3, Vec3)>,
    lamps: Vec<Lamp>,
    sky: Vec3,
    horizon: Vec3,
    ambient: f32,
    /// How far the picture of the sky is turned.
    sky_picture: Option<(Picture, f32)>,
}

impl BounceScene {
    /// Takes what is drawn as meshes. `moves` says what to leave out, because it
    /// will be elsewhere later.
    pub fn new(world: &mut World, moves: impl Fn(&World, Entity) -> bool) -> Self {
        let mut found = Vec::new();
        // Those that are joined into one are there on their own too.
        type Alone = (Without<Disabled>, Without<crate::render::joined::Whole>);
        let mut all = world.query_filtered::<(Entity, &MeshRenderer, &GlobalTransform), Alone>();
        for (entity, renderer, place) in all.iter(world) {
            if !moves(world, entity) {
                found.push((*renderer, place.0));
            }
        }
        let meshes = world.resource::<Assets<Mesh>>();
        let materials = world.resource::<Assets<Material>>();
        let images = world.resource::<Assets<Image>>();
        let (mut pictures, mut known_pictures) = (Vec::new(), HashMap::new());
        let (mut paints, mut known_paints) = (Vec::new(), HashMap::new());
        let (mut triangles, mut faces) = (Vec::new(), Vec::new());
        for (renderer, matrix) in found {
            let (Some(mesh), Some(material)) =
                (meshes.get(renderer.mesh), materials.get(renderer.material))
            else {
                continue;
            };
            // Light goes through glass and water, and grass is too fine.
            let solid = !matches!(material.surface, Surface::Water | Surface::Grass)
                && !matches!(material.transparency, Transparency::Blend)
                && mesh.skin.is_none();
            if !solid {
                continue;
            }
            let mut picture = |handle: Option<crate::assets::Handle<Image>>| {
                let handle = handle?;
                let image = images.get(handle).filter(|image| image.width > 0)?;
                Some(*known_pictures.entry(handle.index).or_insert_with(|| {
                    pictures.push(Picture::new(image, true));
                    pictures.len() - 1
                }))
            };
            let paint = *known_paints
                .entry(renderer.material.index)
                .or_insert_with(|| {
                    paints.push(Paint {
                        color: material.color,
                        texture: picture(material.texture),
                        glow: material.emissive,
                        glow_texture: picture(material.emissive_texture),
                        uv: material.uv,
                        slant: material.uv_slant,
                        cutout: match material.transparency {
                            Transparency::Cutout(limit) => limit,
                            _ => 0.0,
                        },
                        double_sided: material.double_sided,
                    });
                    paints.len() - 1
                });
            let turn = Mat3::from_mat4(matrix).inverse().transpose();
            let mirrored = matrix.determinant() < 0.0;
            for three in mesh.indices.as_chunks::<3>().0 {
                let mut three = [three[0], three[1], three[2]];
                if mirrored {
                    three.swap(1, 2);
                }
                let corners = three.map(|at| mesh.vertices[at as usize]);
                let places = corners.map(|it| matrix.transform_point3(it.position.into()));
                let triangle = Triangle {
                    corner: places[0],
                    one: places[1] - places[0],
                    two: places[2] - places[0],
                };
                if triangle.one.cross(triangle.two).length_squared() < 1e-16 {
                    continue;
                }
                let color = corners[0].color.map(|byte| byte as f32 / 255.0);
                triangles.push(triangle);
                faces.push(Face {
                    normals: corners.map(|it| (turn * Vec3::from(it.normal)).normalize_or_zero()),
                    uvs: corners.map(|it| it.uv.into()),
                    color: Vec4::from_array(color).with_w(1.0),
                    paint,
                });
            }
        }

        let environment = world.resource::<Environment>().clone();
        let skybox = &environment.skybox;
        let sky_picture = images
            .find(&skybox.image)
            .filter(|_| !skybox.image.is_empty())
            .and_then(|handle| images.get(handle))
            .filter(|image| image.width > 0)
            .map(|image| {
                let mut picture = Picture::new(image, true);
                for pixel in &mut picture.pixels {
                    *pixel = light_behind(pixel.truncate()).extend(1.0) * skybox.image_brightness;
                }
                (picture, skybox.image_turn / 360.0)
            });
        let sun = world
            .query::<(&DirectionalLight, &GlobalTransform)>()
            .iter(world)
            .next()
            .map(|(light, place)| {
                let toward = place.0.z_axis.truncate().normalize_or(Vec3::Y);
                (toward, light.color * light.intensity)
            });
        let lamps = world
            .query::<(&PointLight, &GlobalTransform, Option<&SpotCone>)>()
            .iter(world)
            .map(|(light, place, cone)| Lamp {
                light: *light,
                place: place.0.w_axis.truncate(),
                cone: cone.map(|cone| {
                    let ahead = -place.0.z_axis.truncate().normalize_or(Vec3::Z);
                    let (inner, outer) = cone.cosines();
                    (ahead, inner, outer)
                }),
            })
            .collect();
        Self {
            boxes: Boxes::new(&triangles),
            faces,
            paints,
            pictures,
            sun,
            lamps,
            sky: environment.sky.truncate(),
            horizon: environment.horizon.truncate(),
            ambient: environment.ambient,
            sky_picture,
        }
    }

    pub fn triangles(&self) -> usize {
        self.faces.len()
    }

    /// Finds out the light around a place. Nothing if it was stopped.
    pub fn bake(
        &self,
        middle: Vec3,
        light: &BouncedLight,
        settings: Bake,
        progress: &Progress,
    ) -> Option<LightGrid> {
        let count = light.count();
        let mut grid = LightGrid {
            low: middle - light.size * 0.5,
            size: light.size,
            count,
            places: Vec::new(),
        };
        let places = count.element_product() as usize;
        let rays_of = |turn: u32| match turn == settings.bounces {
            true => settings.rays.max(16),
            false => (settings.rays / EARLY).max(16),
        };
        let whole: usize = (0..=settings.bounces)
            .map(|turn| places * rays_of(turn) as usize)
            .sum();
        let done = AtomicUsize::new(0);
        for turn in 0..=settings.bounces {
            let ways = ways(rays_of(turn));
            let next = each(places, |index| {
                if progress.stop.load(Ordering::Relaxed) {
                    return (Place::default(), true);
                }
                let seen = self.gather(&grid, index, &ways);
                let sum = done.fetch_add(ways.len(), Ordering::Relaxed) + ways.len();
                let share = (sum as f64 / whole as f64 * 1000.0) as u32;
                progress.done.fetch_max(share, Ordering::Relaxed);
                seen
            });
            if progress.stop.load(Ordering::Relaxed) {
                return None;
            }
            grid.places = fill(&grid, next);
        }
        Some(grid)
    }

    /// What reaches one place, and whether that is out in the open.
    fn gather(&self, before: &LightGrid, index: usize, ways: &[Vec3]) -> (Place, bool) {
        let from = before.place(index);
        // Turned differently for every place, so that what the rays miss does not
        // show as a pattern.
        let turn = turned(index as u32);
        let mut all = Place::default();
        let mut backs = 0;
        for way in ways {
            let way = turn * *way;
            let (light, sky) = match self.first(from, way) {
                None => (self.sky_light(way), 1.0),
                Some(hit) => match self.surface(before, from, way, &hit) {
                    Some(light) => (light, 0.0),
                    None => {
                        backs += 1;
                        continue;
                    }
                },
            };
            for (side, axis) in all.iter_mut().zip(AXES) {
                *side += light.extend(sky) * axis.dot(way).max(0.0);
            }
        }
        // The share that light from all sides alike would have, is 1.
        let whole = 4.0 / ways.len() as f32;
        (
            all.map(|side| side * whole),
            (backs as f32) < ways.len() as f32 * INSIDE,
        )
    }

    fn first(&self, from: Vec3, way: Vec3) -> Option<Hit> {
        self.boxes.first(from, way, FAR, |hit| !self.is_hole(hit))
    }

    fn hidden(&self, from: Vec3, way: Vec3, most: f32) -> bool {
        self.boxes.any(from, way, most, |hit| !self.is_hole(hit))
    }

    fn is_hole(&self, hit: &Hit) -> bool {
        let face = &self.faces[hit.triangle as usize];
        let paint = &self.paints[face.paint];
        paint.cutout > 0.0
            && paint.texture.is_some_and(|texture| {
                let seen = self.pictures[texture].look(face.uv(paint, hit));
                seen.w * paint.color.w < paint.cutout
            })
    }

    /// The light that a surface sends back along a ray. Nothing from behind.
    fn surface(&self, before: &LightGrid, from: Vec3, way: Vec3, hit: &Hit) -> Option<Vec3> {
        let face = &self.faces[hit.triangle as usize];
        let paint = &self.paints[face.paint];
        let mut normal = face.normal(hit);
        if normal.dot(way) > 0.0 {
            if !paint.double_sided {
                return None;
            }
            normal = -normal;
        }
        let uv = face.uv(paint, hit);
        let look =
            |texture: Option<usize>| texture.map_or(Vec4::ONE, |at| self.pictures[at].look(uv));
        // Even white paint keeps a little.
        let color = (paint.color * face.color * look(paint.texture)).truncate();
        let color = color.clamp(Vec3::ZERO, Vec3::splat(0.95));
        let glow = paint.glow * look(paint.glow_texture).truncate();
        let glow = glow * (MOST_GLOW / glow.max_element().max(MOST_GLOW));
        let place = from + way * hit.away + normal * OFF;
        let mut light = self.direct(place, normal);
        if !before.places.is_empty() {
            light += before.look(place, normal).truncate();
        }
        Some(color * light + glow)
    }

    /// The light of the sun and of lamps, in the unit of [`LightGrid`]: what a white
    /// surface sends back.
    fn direct(&self, place: Vec3, normal: Vec3) -> Vec3 {
        let mut light = Vec3::ZERO;
        if let Some((toward, color)) = self.sun {
            let falls = normal.dot(toward);
            if falls > 0.0 && !self.hidden(place, toward, FAR) {
                light += color * falls;
            }
        }
        for lamp in &self.lamps {
            let offset = lamp.place - place;
            let away = offset.length().max(0.1);
            let toward = offset / away;
            let falls = normal.dot(toward);
            if away >= lamp.light.range || falls <= 0.0 {
                continue;
            }
            let cone = lamp.cone.map_or(1.0, |(ahead, inner, outer)| {
                let share = (-toward.dot(ahead) - outer) / (inner - outer).max(1e-4);
                let share = share.clamp(0.0, 1.0);
                share * share * (3.0 - 2.0 * share)
            });
            let ratio = (away / lamp.light.range).powi(4);
            let window = (1.0 - ratio).max(0.0);
            // Most lamps are inside of a shade or a bulb, which must not hide them.
            let free = away - LAMP_ROOM;
            if cone <= 0.0 || (free > 0.0 && self.hidden(place, toward, free)) {
                continue;
            }
            light += lamp.light.color * lamp.light.intensity * falls * window * window * cone
                / (away * away);
        }
        light / PI
    }

    /// The sky as the shader draws it, without clouds and without the sun, which
    /// shines by itself.
    fn sky_light(&self, way: Vec3) -> Vec3 {
        let color = match &self.sky_picture {
            Some((picture, turn)) => {
                let around = way.x.atan2(-way.z) / TAU + 0.5 + turn;
                let down = way.y.clamp(-1.0, 1.0).acos() / PI;
                picture.look(Vec2::new(around, down.min(0.9999))).truncate()
            }
            // Below is ground, which `Environment` gives the same colors everywhere.
            None if way.y < 0.0 => self.horizon * Vec3::new(0.34, 0.32, 0.28),
            None => self.horizon.lerp(self.sky, way.y.powf(0.55)),
        };
        color * self.ambient
    }
}

/// The brightest that a glowing surface counts. A bulb that is brighter is so small that
/// only few rays would find it, which makes spots on the walls. Its lamp lights those.
const MOST_GLOW: f32 = 4.0;

/// How much room a lamp has around it that throws no shadow, in meters.
const LAMP_ROOM: f32 = 0.18;

impl Face {
    fn normal(&self, hit: &Hit) -> Vec3 {
        let [a, b, c] = self.normals;
        let first = 1.0 - hit.across - hit.down;
        (a * first + b * hit.across + c * hit.down).normalize_or(Vec3::Y)
    }

    fn uv(&self, paint: &Paint, hit: &Hit) -> Vec2 {
        let [a, b, c] = self.uvs;
        let first = 1.0 - hit.across - hit.down;
        let uv = a * first + b * hit.across + c * hit.down;
        let slanted = Vec2::new(
            uv.x * paint.uv.x + uv.y * paint.slant.x,
            uv.y * paint.uv.y + uv.x * paint.slant.y,
        );
        slanted + Vec2::new(paint.uv.z, paint.uv.w)
    }
}

/// The light that film shows as this. As in `shaders/helpers.wgsl`.
fn light_behind(shown: Vec3) -> Vec3 {
    let y = shown.min(Vec3::ONE);
    let a = 2.51 - 2.43 * y;
    let b = 0.03 - 0.59 * y;
    let root = b * b + 0.56 * a * y;
    (Vec3::new(root.x.sqrt(), root.y.sqrt(), root.z.sqrt()) - b) / (1.6 * a)
}

/// Directions that lie evenly all around.
fn ways(count: u32) -> Vec<Vec3> {
    const GOLDEN: f32 = 2.399_963_2;
    let way = |at: u32| {
        let y = 1.0 - (at as f32 + 0.5) / count as f32 * 2.0;
        let wide = (1.0 - y * y).max(0.0).sqrt();
        let (sin, cos) = (at as f32 * GOLDEN).sin_cos();
        Vec3::new(cos * wide, y, sin * wide)
    };
    (0..count).map(way).collect()
}

/// Any turn, but always the same for the same number.
fn turned(number: u32) -> Quat {
    let part = |salt: u32| {
        let mut hash = (number ^ salt).wrapping_mul(0x9e37_79b9);
        hash = (hash ^ hash >> 16).wrapping_mul(0x85eb_ca6b);
        hash = (hash ^ hash >> 13).wrapping_mul(0xc2b2_ae35);
        ((hash ^ hash >> 16) >> 8) as f32 / (1 << 24) as f32
    };
    let (a, b, c) = (part(0x51), part(0x7a2b), part(0x1f_4c33));
    let (one, two) = ((1.0 - a).sqrt(), a.sqrt());
    let (sin_b, cos_b) = (b * TAU).sin_cos();
    let (sin_c, cos_c) = (c * TAU).sin_cos();
    Quat::from_xyzw(one * sin_b, one * cos_b, two * sin_c, two * cos_c).normalize()
}

/// Places inside of walls take the light of those next to them that are not, so that
/// nothing dark or bright comes through where surfaces read between them.
fn fill(grid: &LightGrid, found: Vec<(Place, bool)>) -> Vec<Place> {
    let mut places: Vec<Option<Place>> = found
        .iter()
        .map(|(place, open)| open.then_some(*place))
        .collect();
    let count = grid.count.as_ivec3();
    while places.iter().any(Option::is_none) {
        let before = places.clone();
        let mut changed = false;
        for (index, place) in places.iter_mut().enumerate() {
            if place.is_some() {
                continue;
            }
            let here = glam::IVec3::new(
                index as i32 % count.x,
                index as i32 / count.x % count.y,
                index as i32 / count.x / count.y,
            );
            let mut sum = [Vec4::ZERO; DIRECTIONS];
            let mut next_to = 0.0;
            for axis in AXES {
                let other = here + axis.as_ivec3();
                if other.cmplt(glam::IVec3::ZERO).any() || other.cmpge(count).any() {
                    continue;
                }
                if let Some(light) = &before[grid.at(other.as_uvec3())] {
                    for (sum, light) in sum.iter_mut().zip(light) {
                        *sum += *light;
                    }
                    next_to += 1.0;
                }
            }
            if next_to > 0.0 {
                *place = Some(sum.map(|side| side / next_to));
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    places.into_iter().map(Option::unwrap_or_default).collect()
}

/// Does the same for many numbers, on all cores but one.
fn each<T: Send>(count: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    const TOGETHER: usize = 32;
    let cores = std::thread::available_parallelism().map_or(1, |cores| cores.get());
    let threads = if cfg!(target_arch = "wasm32") {
        1
    } else {
        cores.saturating_sub(1).max(1)
    };
    if threads == 1 {
        return (0..count).map(work).collect();
    }
    let next = AtomicUsize::new(0);
    let mut parts: Vec<(usize, Vec<T>)> = std::thread::scope(|scope| {
        let threads: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let mut mine = Vec::new();
                    loop {
                        let from = next.fetch_add(TOGETHER, Ordering::Relaxed);
                        if from >= count {
                            return mine;
                        }
                        let to = (from + TOGETHER).min(count);
                        mine.push((from, (from..to).map(&work).collect()));
                    }
                })
            })
            .collect();
        threads
            .into_iter()
            .flat_map(|thread| thread.join().expect("no ray panics"))
            .collect()
    });
    parts.sort_by_key(|(from, _)| *from);
    parts.into_iter().flat_map(|(_, part)| part).collect()
}
