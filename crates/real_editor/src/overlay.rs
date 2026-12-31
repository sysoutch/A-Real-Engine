//! Finding what is under the mouse, and the lines drawn into the scene view.

use std::collections::HashMap;

use egui::Pos2;
use real_audio::AudioSource;
use real_engine::glam::IVec2;
use real_engine::prelude::*;
use real_engine::render::BouncedLight;
use real_nav::{LinkKind, NavLink, NavObstacle};
use real_particles::ParticleEmitter;
use real_paths::{PathPart, Pathway};
use real_physics::{Collider, ColliderShape, Dimension};
use real_runtime::{FakePicture, GeometryNodes, GeometryPart};
use real_terrain::{Terrain, Volume};

use crate::camera::{EditorCamera, Ray, Screen};
use crate::document::Id;
use crate::icons;
use crate::live::{Live, Shows, Stage};

/// The smallest box around something, in its own space.
#[derive(Debug, Clone, Copy)]
pub struct Bounds {
    pub min: Vec3,
    pub max: Vec3,
}

impl Bounds {
    pub fn around(points: impl Iterator<Item = Vec3>) -> Option<Self> {
        points.fold(None, |bounds: Option<Self>, point| {
            Some(match bounds {
                None => Self {
                    min: point,
                    max: point,
                },
                Some(bounds) => Self {
                    min: bounds.min.min(point),
                    max: bounds.max.max(point),
                },
            })
        })
    }

    /// Its corners, moved by `matrix`.
    pub fn corners(&self, matrix: Mat4) -> [Vec3; 8] {
        std::array::from_fn(|index| {
            let pick = |bit: usize| {
                if index >> bit & 1 == 0 {
                    self.min
                } else {
                    self.max
                }
            };
            matrix.transform_point3(Vec3::new(pick(0).x, pick(1).y, pick(2).z))
        })
    }

    fn hit(&self, ray: &Ray) -> bool {
        let (a, b) = (
            (self.min - ray.origin) / ray.direction,
            (self.max - ray.origin) / ray.direction,
        );
        let (near, far) = (a.min(b).max_element(), a.max(b).min_element());
        // Comparing this way round lets a NaN count as a hit.
        !(near > far + 1e-4 || far < 0.0)
    }
}

#[derive(Default)]
pub struct Picker {
    /// With the version of the mesh that they were measured for.
    bounds: HashMap<Handle<Mesh>, (u64, Option<Bounds>)>,
}

/// Things without a body of their own, shown as an icon.
pub fn icon(world: &World, entity: Entity) -> Option<&'static str> {
    if world.get::<Stage>(entity).is_some() {
        None
    } else if world.get::<Camera>(entity).is_some() {
        Some(icons::VIDEO_CAMERA)
    } else if world.get::<DirectionalLight>(entity).is_some() {
        Some(icons::SUN)
    } else if let Some(light) = world.get::<Light2d>(entity) {
        Some(match light.kind {
            Light2dKind::Lamp => icons::LIGHTBULB,
            _ => icons::SUN,
        })
    } else if world.get::<PointLight>(entity).is_some() {
        Some(icons::LIGHTBULB)
    } else if world.get::<BouncedLight>(entity).is_some() {
        Some(icons::LIGHTBULB_FILAMENT)
    } else if world.get::<ParticleEmitter>(entity).is_some() {
        Some(icons::SPARKLE)
    } else if world.get::<AudioSource>(entity).is_some() {
        Some(icons::SPEAKER_HIGH)
    } else if let Some(link) = world.get::<NavLink>(entity) {
        Some(match link.kind {
            LinkKind::Climb => icons::LADDER_SIMPLE,
            _ => icons::ARROW_ARC_RIGHT,
        })
    } else if world
        .get::<NavObstacle>(entity)
        .is_some_and(|block| block.size != Vec3::ZERO && world.get::<Collider>(entity).is_none())
    {
        Some(icons::TRAFFIC_CONE)
    } else {
        None
    }
}

impl Picker {
    fn mesh_bounds(&mut self, world: &World, handle: Handle<Mesh>) -> Option<Bounds> {
        let meshes = world.resource::<Assets<Mesh>>();
        let version = meshes.version(handle)?;
        if let Some((known, bounds)) = self.bounds.get(&handle) {
            if *known == version {
                return *bounds;
            }
        }
        let vertices = meshes.get(handle)?.vertices.iter();
        let bounds = Bounds::around(vertices.map(|vertex| vertex.position.into()));
        self.bounds.insert(handle, (version, bounds));
        bounds
    }

    /// Like [`Self::bounds`], including the parts of the entity's prefab.
    pub fn whole(&mut self, world: &World, entity: Entity) -> Option<Bounds> {
        let place = |entity| world.get::<GlobalTransform>(entity).map(|global| global.0);
        let inverse = place(entity)?.inverse();
        let mut inside = vec![entity];
        let mut points = Vec::new();
        while let Some(part) = inside.pop() {
            let children = world.get::<Children>(part).into_iter().flatten();
            // The sprite of a fake 3D object is as large as its model.
            let own = children.filter(|&&child| {
                world.get::<Shows>(child).is_none() && world.get::<FakePicture>(child).is_none()
            });
            inside.extend(own);
            if part == entity {
                points.extend(self.bounds(world, part).iter().flat_map(|b| [b.min, b.max]));
            } else if let (Some(bounds), Some(matrix)) = (self.bounds(world, part), place(part)) {
                points.extend(bounds.corners(inverse * matrix));
            }
        }
        Bounds::around(points.into_iter().filter(|point| point.is_finite()))
    }

    /// The box around an entity's picture, in its own space.
    pub fn bounds(&mut self, world: &World, entity: Entity) -> Option<Bounds> {
        if let Some(renderer) = world.get::<MeshRenderer>(entity) {
            return self.mesh_bounds(world, renderer.mesh);
        }
        if let Some(ground) = ground(world, entity) {
            return Some(Bounds {
                min: ground.low(),
                max: ground.high(),
            });
        }
        if let Some((map, size)) = real_tiles::map_of(world, entity) {
            let (low, high) = map.bounds()?;
            return Some(Bounds {
                min: (low.as_vec2() * size).extend(0.0),
                max: ((high + 1).as_vec2() * size).extend(0.0),
            });
        }
        if let Some((size, middle)) = real_ui::text_area(world, entity) {
            return Some(Bounds {
                min: (middle - size * 0.5).extend(0.0),
                max: (middle + size * 0.5).extend(0.0),
            });
        }
        let size = world.get::<Sprite>(entity)?.size;
        let half = size.extend(0.0) * 0.5;
        // Pictures from all around know where the object is from their middle, and how
        // large it is. If they turn to the camera, the frame is that of the object.
        let views = world.get::<SpriteViews>(entity);
        let turns = world.get::<Standing>(entity).is_none_or(|one| one.turns);
        if let Some(views) = views.filter(|views| views.reach.min_element() > 0.0) {
            let lowest = views.lowest.to_radians().cos().max(0.1);
            let deep = if turns { views.reach.y } else { 0.0 };
            let top = (size.y * 0.5 - views.origin.y) / lowest;
            return Some(Bounds {
                min: Vec3::new(-views.reach.x, -views.below.abs(), -deep),
                max: Vec3::new(views.reach.x, top, deep),
            });
        }
        let middle = views.map_or(Vec3::ZERO, |views| -views.origin.extend(0.0));
        Some(Bounds {
            min: middle - half,
            max: middle + half,
        })
    }

    /// The entity at a point on screen.
    pub fn pick(&mut self, live: &mut Live, screen: &Screen, pointer: Pos2) -> Option<Id> {
        let entities = bodies(live);
        let world = &live.app.world;
        let ray = screen.ray(pointer);

        let mut icon_hit: Option<(f32, Entity)> = None;
        let mut body_hit: Option<(f32, Entity)> = None;
        for (entity, matrix) in entities {
            let place = matrix.w_axis.truncate();
            if icon(world, entity).is_some() {
                let distance = screen.project(place).map(|at| at.distance(pointer));
                if let Some(distance) = distance.filter(|distance| *distance < 14.0) {
                    if icon_hit.is_none_or(|(best, _)| distance < best) {
                        icon_hit = Some((distance, entity));
                    }
                }
            }
            if let Some(distance) = self.distance(world, entity, matrix, &ray) {
                if body_hit.is_none_or(|(best, _)| distance <= best) {
                    body_hit = Some((distance, entity));
                }
            }
        }
        let (_, entity) = icon_hit.or(body_hit)?;
        live.id_of(entity)
    }

    /// How far along a ray the body of an entity is, in lengths of the ray's
    /// direction. `None` if the ray misses it, or if it has no body.
    pub fn distance(
        &mut self,
        world: &World,
        entity: Entity,
        matrix: Mat4,
        ray: &Ray,
    ) -> Option<f32> {
        if world.get::<Pathway>(entity).is_some() {
            // Only its surface, which is not an object of its own.
            let parts = world.get::<Children>(entity)?.iter();
            let on = parts.filter(|part| world.get(*part) == Some(&PathPart::Surface));
            let hits = on.filter_map(|part| self.distance(world, part, matrix, ray));
            return hits.min_by(f32::total_cmp);
        }
        if world.get::<GeometryNodes>(entity).is_some() {
            // Its parts are not objects of their own either.
            let parts = world.get::<Children>(entity)?.iter();
            let own = parts.filter(|part| world.get::<GeometryPart>(*part).is_some());
            let hits = own.filter_map(|part| self.distance(world, part, matrix, ray));
            return hits.min_by(f32::total_cmp);
        }
        let bounds = self.bounds(world, entity)?;
        let inverse = matrix.inverse();
        // Keeping the length makes distances comparable between objects.
        let local = Ray {
            origin: inverse.transform_point3(ray.origin),
            direction: inverse.transform_vector3(ray.direction),
        };
        if !inverse.is_finite() || !bounds.hit(&local) {
            return None;
        }
        if let Some(ground) = ground(world, entity) {
            let length = local.direction.length().max(1e-9);
            let far = bounds.max.distance(bounds.min) + local.origin.distance(bounds.min);
            let hit = ground.ray(local.origin, local.direction / length, far);
            return hit.map(|far| far / length);
        }
        if let Some((map, size)) = real_tiles::map_of(world, entity) {
            // Only where a tile is.
            let shown = map.layers.iter().filter(|layer| layer.shown);
            let hits = shown.filter_map(|layer| {
                let at = local.plane(Vec3::Z * layer.z, Vec3::Z)?;
                let place = (at.truncate() / size).floor().as_ivec2();
                let far = (at - local.origin).length() / local.direction.length().max(1e-9);
                (!layer.get(place).is_empty()).then_some(far)
            });
            return hits.min_by(f32::total_cmp);
        }
        match world.get::<MeshRenderer>(entity) {
            Some(renderer) => world
                .resource::<Assets<Mesh>>()
                .get(renderer.mesh)
                .and_then(|mesh| hit_mesh(mesh, &local)),
            None => local
                .plane(Vec3::ZERO, Vec3::Z)
                .map(|point| (point - local.origin).length() / local.direction.length().max(1e-9)),
        }
    }
}

fn ground(world: &World, entity: Entity) -> Option<&Volume> {
    let terrain = world.get::<Terrain>(entity)?;
    world.resource::<Assets<Volume>>().get(terrain.volume)
}

/// Everything that has a place in the world, with that place.
pub fn bodies(live: &mut Live) -> Vec<(Entity, Mat4)> {
    let world = &mut live.app.world;
    let mut placed = world.query_filtered::<(Entity, &GlobalTransform), Without<Generated>>();
    let placed = placed.iter(world);
    placed.map(|(entity, place)| (entity, place.0)).collect()
}

/// Distance to the closest triangle, in lengths of the ray's direction.
fn hit_mesh(mesh: &Mesh, ray: &Ray) -> Option<f32> {
    let corner = |index: u32| Vec3::from(mesh.vertices[index as usize].position);
    mesh.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|triangle| {
            let a = corner(triangle[0]);
            let (ab, ac) = (corner(triangle[1]) - a, corner(triangle[2]) - a);
            let p = ray.direction.cross(ac);
            let scale = ab.dot(p);
            if scale.abs() < 1e-12 {
                return None;
            }
            let offset = ray.origin - a;
            let u = offset.dot(p) / scale;
            let q = offset.cross(ab);
            let v = ray.direction.dot(q) / scale;
            let distance = ac.dot(q) / scale;
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && distance > 0.0).then_some(distance)
        })
        .min_by(f32::total_cmp)
}

const SELECTED: Vec4 = Vec4::new(1.0, 0.45, 0.05, 1.0);
const SHAPE: Vec4 = Vec4::new(0.1, 0.9, 0.3, 1.0);
const INFO: Vec4 = Vec4::new(0.9, 0.8, 0.3, 0.9);

fn push(lines: &mut Vec<Line>, from: Vec3, to: Vec3, color: Vec4) {
    lines.push(Line { from, to, color });
}

fn push_box(lines: &mut Vec<Line>, corners: [Vec3; 8], color: Vec4) {
    for index in 0..8 {
        for bit in [1, 2, 4] {
            if index & bit == 0 {
                push(lines, corners[index], corners[index | bit], color);
            }
        }
    }
}

/// `x` and `y` are the circle's half axes. `part` 0.5 gives a half circle.
fn push_arc(lines: &mut Vec<Line>, center: Vec3, x: Vec3, y: Vec3, part: f32, color: Vec4) {
    let steps = 40;
    let at = |step: i32| {
        let (sin, cos) = (step as f32 / steps as f32 * part * std::f32::consts::TAU).sin_cos();
        center + x * cos + y * sin
    };
    for step in 0..steps {
        push(lines, at(step), at(step + 1), color);
    }
}

fn push_ball(lines: &mut Vec<Line>, center: Vec3, axes: [Vec3; 3], color: Vec4) {
    let [x, y, z] = axes;
    for (a, b) in [(x, y), (y, z), (z, x)] {
        push_arc(lines, center, a, b, 1.0, color);
    }
}

pub fn grid(camera: &EditorCamera, screen: &Screen) -> Vec<Line> {
    let mut lines = Vec::new();
    let focus = camera.focus();
    // Lines stay about as far apart on screen at every zoom level.
    let reach = screen.unit_at(focus) * screen.rect.height().max(screen.rect.width());
    let step = 10f32.powf((reach / 12.0).log10().ceil()).max(0.1);
    let count = 40;
    let (u, v) = if camera.two_d {
        (Vec3::X, Vec3::Y)
    } else {
        (Vec3::X, Vec3::Z)
    };
    let snap = |value: f32| (value / step / 10.0).round() as i32 * 10;
    let (middle_u, middle_v) = (snap(focus.dot(u)), snap(focus.dot(v)));
    let radius = count as f32 * step;
    let center = (u * middle_u as f32 + v * middle_v as f32) * step;
    for (along, across, along_middle, across_middle) in
        [(u, v, middle_u, middle_v), (v, u, middle_v, middle_u)]
    {
        for offset in -count..=count {
            let index = across_middle + offset;
            let (color, strength) = match index {
                0 if along == Vec3::X => (Vec3::new(0.8, 0.12, 0.12), 0.8),
                0 if along == Vec3::Y => (Vec3::new(0.2, 0.7, 0.1), 0.8),
                0 => (Vec3::new(0.1, 0.25, 0.9), 0.8),
                index if index % 10 == 0 => (Vec3::splat(0.5), 0.4),
                _ => (Vec3::splat(0.5), 0.15),
            };
            let point = |piece: i32| {
                let place = (along_middle + piece * 10) as f32;
                (along * place + across * index as f32) * step
            };
            // Short pieces, so that each line can fade out towards its ends.
            let fade = |point: Vec3| {
                let near = 1.0 - (point - center).length() / radius;
                color.extend(strength * near.clamp(0.0, 1.0))
            };
            for piece in -count / 10..count / 10 {
                let (from, to) = (point(piece), point(piece + 1));
                let color = fade((from + to) * 0.5);
                if color.w > 0.01 {
                    push(&mut lines, from, to, color);
                }
            }
        }
    }
    lines
}

/// Where an object is. The engine leaves out what is switched off, so that is worked
/// out here from everything above it.
fn place_of(world: &World, entity: Entity) -> Option<Mat4> {
    match real_scene::is_resting(world, entity) {
        true => Some(real_engine::transform::world_matrix(world, entity)),
        false => world.get::<GlobalTransform>(entity).map(|place| place.0),
    }
}

/// Outlines of the selected entities, and what their components cover.
pub fn selection(
    picker: &mut Picker,
    live: &Live,
    selected: &[Id],
    aspect: f32,
    lines: &mut Vec<Line>,
) {
    let world = &live.app.world;
    for entity in selected.iter().filter_map(|&id| live.entity(id)) {
        let mut inside = vec![entity];
        while let Some(entity) = inside.pop() {
            if let Some(children) = world.get::<Children>(entity) {
                // Those of a prefab are part of its own box.
                let shown = children.iter();
                inside.extend(shown.filter(|&child| world.get::<Shows>(child).is_some()));
            }
            let Some(matrix) = place_of(world, entity) else {
                continue;
            };
            if let Some(bounds) = picker.whole(world, entity) {
                push_box(lines, bounds.corners(matrix), SELECTED);
            }
        }
        let Some(matrix) = place_of(world, entity) else {
            continue;
        };
        let place = matrix.w_axis.truncate();
        let axes = [matrix.x_axis, matrix.y_axis, matrix.z_axis].map(|axis| axis.truncate());
        let turned = axes.map(|axis| axis.normalize_or_zero());

        if let Some(collider) = world.get::<Collider>(entity) {
            let flat = world.get::<Dimension>(entity) == Some(&Dimension::D2);
            push_collider(lines, collider, matrix, flat);
        }
        if let Some(light) = world.get::<PointLight>(entity) {
            push_ball(
                lines,
                place,
                [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| axis * light.range),
                INFO,
            );
        }
        if let Some(light) = world.get::<BouncedLight>(entity) {
            // It is never turned or scaled.
            let room = Bounds {
                min: -light.size * 0.5,
                max: light.size * 0.5,
            };
            push_box(lines, room.corners(Mat4::from_translation(place)), INFO);
        }
        match world.get::<Light2d>(entity) {
            Some(light) if light.kind == Light2dKind::Lamp => {
                let step = std::f32::consts::TAU / 48.0;
                let on_ring = |index: i32| {
                    place + (Vec2::from_angle(index as f32 * step) * light.range).extend(0.0)
                };
                for index in 0..48 {
                    push(lines, on_ring(index), on_ring(index + 1), INFO);
                }
            }
            Some(light) if light.kind == Light2dKind::Sun => {
                for x in [-0.8, -0.4, 0.0, 0.4, 0.8] {
                    let from = place + turned[0] * x;
                    push(lines, from, from - turned[1] * 2.5, INFO);
                }
            }
            _ => {}
        }
        if world.get::<DirectionalLight>(entity).is_some() {
            for (x, y) in [(0.0, 0.0), (0.4, 0.0), (-0.4, 0.0), (0.0, 0.4), (0.0, -0.4)] {
                let from = place + turned[0] * x + turned[1] * y;
                push(lines, from, from - turned[2] * 2.5, INFO);
            }
        }
        if let Some(camera) = world.get::<Camera>(entity) {
            let mut shown = *camera;
            match &mut shown.projection {
                // The real far end is usually too far away to be useful.
                Projection::Perspective { far, near, .. } => *far = far.min(*near + 8.0),
                Projection::Orthographic { near, far, .. } => (*near, *far) = (-0.01, 0.01),
            }
            let turn = Mat4::from_cols(
                turned[0].extend(0.0),
                turned[1].extend(0.0),
                turned[2].extend(0.0),
                place.extend(1.0),
            );
            let inverse = turn * shown.matrix(aspect).inverse();
            let corners = std::array::from_fn(|index| {
                let pick = |bit: usize| if index >> bit & 1 == 0 { -1.0 } else { 1.0 };
                inverse.project_point3(Vec3::new(pick(0), pick(1), (index >> 2) as f32))
            });
            push_box(lines, corners, INFO);
        }
    }
}

fn push_collider(lines: &mut Vec<Line>, collider: &Collider, matrix: Mat4, flat: bool) {
    let center = matrix.transform_point3(collider.offset);
    let axes = [matrix.x_axis, matrix.y_axis, matrix.z_axis].map(|axis| axis.truncate());
    // Round shapes stay round under an uneven scale.
    let even = |radius: f32| {
        let used = if flat { 2 } else { 3 };
        let size = axes[..used]
            .iter()
            .map(|axis| axis.length())
            .fold(0.0, f32::max);
        axes.map(|axis| axis.normalize_or_zero() * radius * size)
    };
    match &collider.shape {
        ColliderShape::Box { size } => {
            let mut half = *size * 0.5;
            if flat {
                half.z = 0.0;
            }
            let bounds = Bounds {
                min: collider.offset - half,
                max: collider.offset + half,
            };
            push_box(lines, bounds.corners(matrix), SHAPE);
        }
        ColliderShape::Sphere { radius } => {
            let [x, y, z] = even(*radius);
            if flat {
                push_arc(lines, center, x, y, 1.0, SHAPE);
            } else {
                push_ball(lines, center, [x, y, z], SHAPE);
            }
        }
        ColliderShape::Capsule { radius, height } => {
            let [x, y, z] = even(*radius);
            let up = axes[1] * (height * 0.5 - radius).max(0.0);
            let sides: &[Vec3] = if flat { &[x] } else { &[x, z] };
            for &side in sides {
                push_arc(lines, center + up, side, y, 0.5, SHAPE);
                push_arc(lines, center - up, side, -y, 0.5, SHAPE);
                push(lines, center + up + side, center - up + side, SHAPE);
                push(lines, center + up - side, center - up - side, SHAPE);
            }
            if !flat {
                push_arc(lines, center + up, x, z, 1.0, SHAPE);
                push_arc(lines, center - up, x, z, 1.0, SHAPE);
            }
        }
        ColliderShape::Convex { points } => {
            if let Some(bounds) = Bounds::around(points.iter().map(|p| *p + collider.offset)) {
                push_box(lines, bounds.corners(matrix), SHAPE);
            }
        }
        ColliderShape::Parts { parts } => {
            for part in parts {
                let next = part.iter().cycle().skip(1);
                for (from, to) in part.iter().zip(next) {
                    let place = |point: &Vec3| matrix.transform_point3(*point + collider.offset);
                    push(lines, place(from), place(to), SHAPE);
                }
            }
        }
        ColliderShape::Cells { cells, size, .. } => {
            let known: std::collections::HashSet<_> = cells.iter().copied().collect();
            for cell in cells {
                let place = |x: i32, y: i32| {
                    let at = (*cell + IVec2::new(x, y)).as_vec2() * *size;
                    matrix.transform_point3(at.extend(0.0) + collider.offset)
                };
                for (way, from, to) in [
                    (IVec2::Y, (0, 1), (1, 1)),
                    (IVec2::NEG_Y, (0, 0), (1, 0)),
                    (IVec2::X, (1, 0), (1, 1)),
                    (IVec2::NEG_X, (0, 0), (0, 1)),
                ] {
                    if !known.contains(&(*cell + way)) {
                        push(lines, place(from.0, from.1), place(to.0, to.1), SHAPE);
                    }
                }
            }
        }
        ColliderShape::Mesh { vertices, indices } => {
            let corner = |index: u32| {
                let point = vertices.get(index as usize).copied().unwrap_or_default();
                matrix.transform_point3(point + collider.offset)
            };
            for [a, b, c] in indices {
                for (from, to) in [(a, b), (b, c), (c, a)] {
                    push(lines, corner(*from), corner(*to), SHAPE);
                }
            }
        }
    }
}
