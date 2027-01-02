//! Static batching: things that stand still and share a material are joined into
//! one mesh, so that the graphics card gets one draw call for many of them. Equal
//! meshes are drawn together anyway (instancing), this is for different ones.
//! Materials that only differ in their color count as one: the color goes into the
//! corners of the mesh.
//!
//! Nobody has to say what stands still. What did not move for a while is joined, and
//! as soon as one of the parts moves, changes, is hidden or goes away, all of them are
//! on their own again. The parts keep all their components, so scripts and physics
//! notice nothing of it.

use std::collections::{HashMap, VecDeque};
use std::hash::{DefaultHasher, Hash, Hasher};

use bevy_ecs::entity_disabling::Disabled;
use bevy_ecs::prelude::*;
use glam::{IVec3, Mat3, Mat4, Vec3, Vec4};

use super::{
    AllTriangles, AlwaysDrawn, Culling, DrawOrder, EdgeBlend, FullShadow, Layers, LowPoly,
    Material, Mesh, MeshRenderer, NoShadow, OnlyShadow, ShaderValues, SimpleMeshes, Surface, Tint,
    Transparency, Unshown, Vertex, ViewMode,
};
use crate::assets::{Assets, Handle};
use crate::time::Time;
use crate::transform::{Generated, GlobalTransform, Transform};

/// Seconds between two looks at what stands still. What did not move from one to the
/// next does. Every group that comes apart doubles them.
const LOOK_EVERY: f32 = 0.5;
const LOOK_AT_LEAST_EVERY: f32 = 30.0;
/// Things are joined with others in the same cube of this size, in meters, so that
/// what is outside of the picture can still be left out.
const CELL: f32 = 16.0;
/// Larger meshes gain nothing, because one call more is not what they cost.
const LARGEST_PART: usize = 4_000;
/// Many copies of one mesh are drawn with one call as they are.
const MOST_IN_COPIES: usize = 12_000;
/// The brightest color of a group is at most so many times twice as bright as the
/// darkest one.
const BRIGHTNESS_STEP: f32 = 2.0;
/// A group has to stand for at least this many calls. It is larger than its parts, so
/// it is drawn into more of the shadow maps, and small groups lose more there than they
/// gain.
const LEAST_CALLS: f32 = 3.0;
const LARGEST_GROUP: usize = 40_000;
/// Vertices of all groups together, for the memory of phones.
const MOST_IN_ALL: usize = if cfg!(any(target_arch = "wasm32", target_os = "android")) {
    400_000
} else {
    2_000_000
};

/// Is drawn as a part of this group, and not on its own.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Joined {
    whole: Entity,
    /// Large enough to have others behind it. The whole one has too many triangles to
    /// find out what is hidden, so its parts still do that.
    pub(super) hides: bool,
}

/// Meters from the middle to the furthest corner, from where on a part hides others.
const HIDES: f32 = 0.8;

/// The one that is drawn in the place of its parts.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Whole;

/// Moved or changed after it had been joined, so it will do that again.
#[derive(Component, Debug, Clone, Copy)]
pub(crate) struct Restless;

/// Everything that makes a thing differ from others with its material.
type Special = Or<(
    With<Tint>,
    With<NoShadow>,
    With<OnlyShadow>,
    With<FullShadow>,
    With<AllTriangles>,
    With<AlwaysDrawn>,
    With<ShaderValues>,
    With<Layers>,
    With<DrawOrder>,
    Changed<EdgeBlend>,
    With<Whole>,
    With<Unshown>,
)>;
type Usual = (
    (
        Without<Tint>,
        Without<NoShadow>,
        Without<OnlyShadow>,
        Without<FullShadow>,
        Without<AllTriangles>,
        Without<AlwaysDrawn>,
        Without<ShaderValues>,
        Without<Layers>,
        Without<DrawOrder>,
        Without<Whole>,
    ),
    Without<Joined>,
    Without<Restless>,
    Without<Unshown>,
);

/// Shows the mesh of an object, or leaves it out, see [`Unshown`].
pub fn show_mesh(world: &mut World, entity: Entity, shown: bool) {
    let Ok(mut entity) = world.get_entity_mut(entity) else {
        return;
    };
    match shown {
        // It did not move, so it may be joined with others again.
        true => entity.remove::<(Unshown, Restless)>(),
        false => entity.insert(Unshown),
    };
}

/// What a thing looked like when it was last looked at.
#[derive(Clone, Copy, PartialEq)]
struct Seen {
    matrix: Mat4,
    mesh: u32,
    material: u32,
    low: Option<(u32, u32, u32)>,
}

impl Seen {
    fn new(renderer: &MeshRenderer, low: Option<&LowPoly>, place: &GlobalTransform) -> Self {
        Self {
            matrix: place.0,
            mesh: renderer.mesh.index,
            material: renderer.material.index,
            low: low.map(|low| (low.mesh.index, low.material.index, low.distance.to_bits())),
        }
    }
}

struct Group {
    /// Its corners have the colors of several materials.
    painted: bool,
    /// Its own materials then.
    paints: Vec<Handle<Material>>,
    entity: Entity,
    parts: Vec<Entity>,
    /// Its parts look different when one of these does.
    meshes: Vec<(Handle<Mesh>, Option<u64>)>,
    materials: Vec<(Handle<Material>, Option<u64>)>,
    made: [Option<Handle<Mesh>>; 2],
    vertices: usize,
}

#[derive(Resource, Default)]
pub(crate) struct Joining {
    groups: Vec<Group>,
    /// Will be joined, one group for each picture.
    planned: VecDeque<Vec<Entity>>,
    seen: HashMap<Entity, Seen>,
    /// Until the next look, and how long the last wait was.
    wait: f32,
    pause: f32,
    /// Meshes of groups that came apart, to be used again.
    spare: Vec<Handle<Mesh>>,
    spare_paints: Vec<Handle<Material>>,
    looks: Looks,
}

/// What a material is like apart from its color, with the version it had then.
#[derive(Default)]
struct Looks(HashMap<u32, (u64, Option<u64>)>);

impl Looks {
    /// The same number for all that can be joined, or `None` if it never can.
    fn number(&mut self, materials: &Assets<Material>, handle: Handle<Material>) -> Option<u64> {
        let version = materials.version(handle)?;
        if let Some((known, number)) = self.0.get(&handle.index) {
            if *known == version {
                return *number;
            }
        }
        let number = materials
            .get(handle)
            .filter(|material| can_be_joined(material))
            .map(|material| {
                let mut plain = material.clone();
                let color = std::mem::replace(&mut plain.color, Vec4::W * material.color.w);
                let mut hasher = DefaultHasher::new();
                // All of its fields, also those that it gets one day.
                format!("{plain:?}").hash(&mut hasher);
                // Dark and bright ones share no mesh, because the colors of corners
                // are too coarse for that.
                let brightness = color.max_element().max(1e-4).log2() / BRIGHTNESS_STEP;
                (brightness.floor() as i32).hash(&mut hasher);
                hasher.finish()
            });
        self.0.insert(handle.index, (version, number));
        number
    }
}

/// Which things can be joined with each other.
#[derive(PartialEq, Eq, Hash, Clone, Copy)]
struct Kind {
    /// See [`Looks`].
    material: u64,
    /// The material of the lighter version, and from where on it shows.
    low: Option<(u64, u32)>,
    /// How much its edges blend into others.
    soft: u32,
    cell: IVec3,
}

struct Part {
    /// Its mesh and material. Those with the same ones would be drawn together anyway.
    version: (u32, u32),
    entity: Entity,
    size: usize,
    /// How much of a draw call it costs on its own: all copies of a mesh share one,
    /// wherever they are.
    call: f32,
}

pub(crate) fn join_still(world: &mut World) {
    let culling = world.get_resource::<Culling>().copied().unwrap_or_default();
    world.init_resource::<Joining>();
    world.resource_scope(|world, mut joining: Mut<Joining>| {
        // There, every thing has a color of its own.
        let wires = world.get_resource::<ViewMode>() == Some(&ViewMode::Wire);
        if !culling.joined || wires {
            for group in std::mem::take(&mut joining.groups) {
                joining.take_apart(world, group);
            }
            joining.planned.clear();
            joining.seen.clear();
            return;
        }
        joining.let_go(world);
        if let Some(parts) = joining.planned.pop_front() {
            joining.join(world, parts);
            return;
        }
        joining.wait -= world.resource::<Time>().real_delta;
        if joining.wait <= 0.0 {
            joining.pause = joining.pause.max(LOOK_EVERY);
            joining.wait = joining.pause;
            joining.look(world);
        }
    });
}

impl Joining {
    /// Takes the groups apart of which something changed.
    fn let_go(&mut self, world: &mut World) {
        if self.groups.is_empty() {
            return;
        }
        type Moved = (
            With<Joined>,
            Or<(
                Changed<GlobalTransform>,
                Changed<MeshRenderer>,
                Changed<LowPoly>,
                Special,
            )>,
        );
        let mut moved = world.query_filtered::<(Entity, &Joined), Moved>();
        let mut moved: Vec<_> = moved
            .iter(world)
            .map(|(part, of)| (part, of.whole))
            .collect();
        // Those that are hidden or gone are not found, and are missing in the count.
        let there = world.query::<&Joined>().iter(world).count();
        let expected: usize = self.groups.iter().map(|group| group.parts.len()).sum();
        if there != expected {
            for group in &self.groups {
                let is_there = |part: &Entity| {
                    let part = world.get_entity(*part);
                    part.is_ok_and(|part| part.contains::<Joined>() && !part.contains::<Disabled>())
                };
                let missing = group.parts.iter().filter(|part| !is_there(part));
                moved.extend(missing.map(|part| (*part, group.entity)));
            }
        }
        let meshes = world.resource::<Assets<Mesh>>();
        let materials = world.resource::<Assets<Material>>();
        let mut apart: Vec<Entity> = moved.iter().map(|(_, group)| *group).collect();
        for group in &mut self.groups {
            let mut same = world.get_entity(group.entity).is_ok();
            same &= group
                .meshes
                .iter()
                .all(|(mesh, version)| meshes.version(*mesh) == *version);
            for (material, version) in &mut group.materials {
                let now = materials.version(*material);
                if now != *version {
                    // Another color is no reason, but glass is.
                    same &= !group.painted;
                    same &= materials.get(*material).is_some_and(can_be_joined);
                    *version = now;
                }
            }
            if !same {
                apart.push(group.entity);
            }
        }
        if apart.is_empty() {
            return;
        }
        for (part, _) in moved {
            if let Ok(mut part) = world.get_entity_mut(part) {
                part.insert(Restless);
            }
        }
        let (gone, stay) = std::mem::take(&mut self.groups)
            .into_iter()
            .partition(|group| apart.contains(&group.entity));
        self.groups = stay;
        let gone: Vec<Group> = gone;
        // With all of its parts gone, it was another scene.
        let is_left = |part: &Entity| world.get_entity(*part).is_ok();
        let another_scene = !gone.iter().any(|group| group.parts.iter().any(is_left));
        for group in gone {
            self.take_apart(world, group);
        }
        self.pause = if another_scene {
            LOOK_EVERY
        } else {
            (self.pause * 2.0).min(LOOK_AT_LEAST_EVERY)
        };
        self.wait = self.pause;
    }

    fn take_apart(&mut self, world: &mut World, group: Group) {
        for part in group.parts {
            if let Ok(mut part) = world.get_entity_mut(part) {
                part.remove::<Joined>();
            }
        }
        if let Ok(entity) = world.get_entity_mut(group.entity) {
            entity.despawn();
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        for mesh in group.made.into_iter().flatten() {
            meshes.set(mesh, Mesh::default());
            self.spare.push(mesh);
        }
        self.spare_paints.extend(group.paints);
    }

    /// Finds out what did not move since the last time, and what can be joined of it.
    fn look(&mut self, world: &mut World) {
        let mut all = world
            .query_filtered::<(Entity, &MeshRenderer, Option<&LowPoly>, &GlobalTransform), Usual>();
        let meshes = world.resource::<Assets<Mesh>>();
        let materials = world.resource::<Assets<Material>>();
        let simple = world.get_resource::<SimpleMeshes>();
        let mut seen = HashMap::with_capacity(self.seen.len());
        let mut copies: HashMap<(u32, u32), usize> = HashMap::new();
        let mut still = Vec::new();
        for (entity, renderer, low, place) in all.iter(world) {
            *copies
                .entry((renderer.mesh.index, renderer.material.index))
                .or_default() += 1;
            let now = Seen::new(renderer, low, place);
            if self.seen.get(&entity) == Some(&now) {
                still.push((entity, *renderer, low.copied(), place.0));
            }
            seen.insert(entity, now);
        }
        self.seen = seen;
        let looks = &mut self.looks;
        let mut look = |mesh: Handle<Mesh>, material: Handle<Material>| {
            let is_plain = |mesh: &Mesh| {
                !mesh.indices.is_empty()
                    && mesh.vertices.len() <= LARGEST_PART
                    && mesh.skin.is_none()
                    && mesh.heat.is_empty()
                    && mesh.extras.is_empty()
            };
            let fits = meshes.get(mesh).is_some_and(is_plain)
                && simple.is_none_or(|simple| simple.get(mesh).is_none());
            fits.then(|| looks.number(materials, material)).flatten()
        };
        let size = |mesh: Handle<Mesh>| meshes.get(mesh).map_or(0, |mesh| mesh.vertices.len());
        // Small ones save the most calls for the least memory.
        still.sort_by_key(|(_, renderer, ..)| size(renderer.mesh));
        let taken: usize = self.groups.iter().map(|group| group.vertices).sum();
        let mut room = MOST_IN_ALL.saturating_sub(taken);
        let mut kinds: HashMap<Kind, Vec<Part>> = HashMap::new();
        for (entity, renderer, low, matrix) in still {
            let count = copies[&(renderer.mesh.index, renderer.material.index)];
            let Some(material) = look(renderer.mesh, renderer.material) else {
                continue;
            };
            let lighter =
                low.map(|low| Some((look(low.mesh, low.material)?, low.distance.to_bits())));
            if lighter == Some(None)
                || size(renderer.mesh) * count > MOST_IN_COPIES
                || !matrix.is_finite()
                || matrix.determinant().abs() < 1e-9
            {
                continue;
            }
            let place = matrix.w_axis.truncate();
            let kind = Kind {
                material,
                low: lighter.flatten(),
                soft: softness(world, entity).to_bits(),
                cell: (place / CELL).floor().as_ivec3(),
            };
            let part = Part {
                version: (renderer.mesh.index, renderer.material.index),
                entity,
                size: size(renderer.mesh) + low.map_or(0, |low| size(low.mesh)),
                call: 1.0 / count as f32,
            };
            if part.size > room {
                break;
            }
            room -= part.size;
            kinds.entry(kind).or_default().push(part);
        }
        for mut parts in kinds.into_values() {
            // Copies of a mesh stay together, or they would cost a call in each group.
            parts.sort_unstable_by_key(|part| (part.version, part.entity));
            let mut group: Vec<Entity> = Vec::new();
            let (mut calls, mut vertices) = (0.0, 0);
            for part in parts {
                if vertices + part.size > LARGEST_GROUP {
                    self.plan(std::mem::take(&mut group), calls);
                    (calls, vertices) = (0.0, 0);
                }
                calls += part.call;
                vertices += part.size;
                group.push(part.entity);
            }
            self.plan(group, calls);
        }
    }

    fn plan(&mut self, parts: Vec<Entity>, calls: f32) {
        if calls >= LEAST_CALLS {
            self.planned.push_back(parts);
        }
    }

    fn join(&mut self, world: &mut World, parts: Vec<Entity>) {
        let mut now = world
            .query_filtered::<(Entity, &MeshRenderer, Option<&LowPoly>, &GlobalTransform), Usual>();
        let meshes = world.resource::<Assets<Mesh>>();
        let parts: Vec<_> = parts
            .into_iter()
            .filter_map(|part| now.get(world, part).ok())
            .map(|(part, renderer, low, place)| (part, *renderer, low, place))
            // It may have moved since it was planned.
            .filter(|(part, renderer, low, place)| {
                self.seen.get(part) == Some(&Seen::new(renderer, *low, place))
            })
            .map(|(part, renderer, low, place)| (part, renderer, low.copied(), place.0))
            .collect();
        let Some((_, first, first_low, _)) = parts.first().copied() else {
            return;
        };
        let middle = parts
            .iter()
            .map(|(.., place)| place.w_axis.truncate())
            .sum::<Vec3>()
            / parts.len() as f32;
        let materials = world.resource::<Assets<Material>>();
        let solid = materials.get(first.material);
        let solid = solid.is_some_and(|material| material.transparency == Transparency::None);
        let whole = parts
            .iter()
            .map(|(_, renderer, _, place)| (renderer.mesh, renderer.material, *place));
        let whole = joined(meshes, materials, whole.collect(), middle);
        let lighter = parts.iter().filter_map(|(_, _, low, place)| {
            Some((low.as_ref()?.mesh, low.as_ref()?.material, *place))
        });
        let lighter = first_low.map(|_| joined(meshes, materials, lighter.collect(), middle));

        let mut used: Vec<Handle<Mesh>> = Vec::new();
        for (_, renderer, low, _) in &parts {
            for mesh in [Some(renderer.mesh), low.map(|low| low.mesh)]
                .into_iter()
                .flatten()
            {
                if !used.contains(&mesh) {
                    used.push(mesh);
                }
            }
        }
        let used = used.into_iter().map(|mesh| (mesh, meshes.version(mesh)));
        let used: Vec<_> = used.collect();
        let mut looks: Vec<Handle<Material>> = Vec::new();
        for (_, renderer, low, _) in &parts {
            for look in [Some(renderer.material), low.map(|low| low.material)]
                .into_iter()
                .flatten()
            {
                if !looks.contains(&look) {
                    looks.push(look);
                }
            }
        }
        let looks = looks.into_iter();
        let looks = looks.map(|look| (look, materials.version(look))).collect();
        let vertices = |mesh: &Mesh| mesh.vertices.len();
        let vertices = vertices(&whole.0) + lighter.as_ref().map_or(0, |(mesh, _)| vertices(mesh));

        let mut paints = Vec::new();
        let mut paint = |world: &mut World, own: Handle<Material>, paint: Option<Material>| {
            let Some(paint) = paint else {
                return own;
            };
            let mut materials = world.resource_mut::<Assets<Material>>();
            let handle = match self.spare_paints.pop() {
                Some(place) => {
                    materials.set(place, paint);
                    place
                }
                None => materials.add(paint),
            };
            paints.push(handle);
            handle
        };
        let material = paint(world, first.material, whole.1);
        let (lighter, low_material) = match (lighter, first_low) {
            (Some((mesh, own)), Some(low)) => (Some(mesh), Some(paint(world, low.material, own))),
            _ => (None, None),
        };

        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut put = |mesh: Mesh| match self.spare.pop() {
            Some(place) => {
                meshes.set(place, mesh);
                place
            }
            None => meshes.add(mesh),
        };
        let mesh = put(whole.0);
        let low_mesh = lighter.map(&mut put);
        let place = Transform::from_translation(middle);
        let soft = softness(world, parts[0].0);
        let mut group = world.spawn((
            Generated,
            Whole,
            EdgeBlend { amount: soft },
            MeshRenderer { mesh, material },
            place,
            GlobalTransform(place.matrix()),
        ));
        if let (Some(mesh), Some(material), Some(low)) = (low_mesh, low_material, first_low) {
            group.insert(LowPoly {
                mesh,
                material,
                distance: low.distance,
            });
        }
        let entity = group.id();
        let meshes = world.resource::<Assets<Mesh>>();
        let hides = parts.iter().map(|(_, renderer, _, place)| {
            let corners = meshes.get(renderer.mesh).into_iter();
            let mut corners = corners.flat_map(|mesh| &mesh.vertices);
            let middle = place.w_axis.truncate();
            solid
                && corners.any(|corner| {
                    let corner = place.transform_point3(corner.position.into());
                    corner.distance_squared(middle) > HIDES * HIDES
                })
        });
        let hides: Vec<bool> = hides.collect();
        let parts: Vec<Entity> = parts.into_iter().map(|(part, ..)| part).collect();
        for (part, hides) in parts.iter().zip(hides) {
            let joined = Joined {
                whole: entity,
                hides,
            };
            world.entity_mut(*part).insert(joined);
        }
        self.groups.push(Group {
            painted: !paints.is_empty(),
            paints,
            entity,
            parts,
            meshes: used,
            materials: looks,
            made: [Some(mesh), low_mesh],
            vertices,
        });
    }
}

/// The [`EdgeBlend`] that counts for a thing: its own, or of what it is inside of.
fn softness(world: &World, entity: Entity) -> f32 {
    let mut next = Some(entity);
    while let Some(entity) = next {
        if let Some(blend) = world.get::<EdgeBlend>(entity) {
            return blend.amount;
        }
        next = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }
    1.0
}

/// Whether many things with this material look the same as one.
fn can_be_joined(material: &Material) -> bool {
    matches!(material.surface, Surface::Lit | Surface::Toon)
        && matches!(
            material.transparency,
            Transparency::None | Transparency::Cutout(_)
        )
        && material.shader.is_none()
        && material.numbers.is_empty()
        && !material.on_top
        // Leaves sway around the foot of their own tree.
        && !(material.color2.w > 0.0 && material.transparency != Transparency::None)
        && material.outline.w == 0.0
        && !material.has_fur()
        // The pattern of a cartoon's shade begins at the foot of each thing.
        && !(material.surface == Surface::Toon && material.extra.y > 0.5)
}

/// One mesh out of many, seen from `middle`. If their materials have different colors,
/// it has them, and needs the material that comes with it.
fn joined(
    meshes: &Assets<Mesh>,
    materials: &Assets<Material>,
    parts: Vec<(Handle<Mesh>, Handle<Material>, Mat4)>,
    middle: Vec3,
) -> (Mesh, Option<Material>) {
    let color = |material| {
        let material = materials.get(material);
        material.map_or(Vec3::ONE, |material| material.color.truncate())
    };
    let first = parts.first().map(|(_, material, _)| *material);
    let same = parts.iter().all(|(_, other, _)| Some(*other) == first);
    // The corners say which part of the brightest color is theirs.
    let most = parts.iter().map(|(_, material, _)| color(*material));
    let most = most.fold(Vec3::splat(1e-6), Vec3::max);
    let mut whole = Mesh::default();
    for (mesh, material, place) in parts {
        let Some(mesh) = meshes.get(mesh) else {
            continue;
        };
        let part = if same {
            Vec3::ONE
        } else {
            color(material) / most
        };
        let painted = |own: [u8; 4]| {
            let [red, green, blue, alpha] = own;
            let own = Vec3::new(red as f32, green as f32, blue as f32) * part;
            let [red, green, blue] = own.round().to_array().map(|byte| byte as u8);
            [red, green, blue, alpha]
        };
        let start = whole.vertices.len() as u32;
        let place = Mat4::from_cols(
            place.x_axis,
            place.y_axis,
            place.z_axis,
            place.w_axis - Vec4::from((middle, 0.0)),
        );
        let turn = Mat3::from_mat4(place).inverse().transpose();
        whole.vertices.extend(mesh.vertices.iter().map(|vertex| {
            let normal = turn * Vec3::from(vertex.normal);
            Vertex {
                position: place.transform_point3(vertex.position.into()).into(),
                normal: normal.normalize_or(Vec3::Y).into(),
                color: painted(vertex.color),
                ..*vertex
            }
        }));
        let triangles = mesh.indices.as_chunks::<3>().0.iter();
        // In a mirror, triangles turn the other way around.
        let mirrored = place.determinant() < 0.0;
        whole.indices.extend(triangles.flat_map(|corners| {
            let [a, b, c] = [corners[0], corners[1], corners[2]].map(|corner| corner + start);
            if mirrored {
                [a, c, b]
            } else {
                [a, b, c]
            }
        }));
    }
    let paint = first.filter(|_| !same);
    let paint = paint.and_then(|first| materials.get(first)).cloned();
    let paint = paint.map(|paint| Material {
        color: most.extend(paint.color.w),
        ..paint
    });
    (whole, paint)
}
