//! Trees and bushes that grow from a few numbers, without any model file.
//!
//! A [`Plant`] grows two parts below its entity: the trunk with its roots and
//! branches, and the crown. The crown is made of bent sheets with a picture of
//! a bough or of leaves, whose gaps are cut out, and it sways in the wind. Both
//! have a version for the low-poly look. Plants with the same numbers share
//! everything, so a forest needs only a few seeds.

mod fir;
mod leafy;
mod paint;
mod shape;

use std::collections::HashSet;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use real_engine::prelude::*;
use real_engine::remembered::Remembered;
use real_engine::render::Uploads;
use serde::{Deserialize, Deserializer, Serialize};

use paint::Shades;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum PlantKind {
    /// A fir with boughs all around its trunk.
    #[default]
    Fir,
    /// A tree with branches and a round crown of leaves.
    Leafy,
    /// Leaves from the ground up, without a trunk.
    Bush,
}

/// A tree or a bush, which stands on the ground where its entity is.
///
/// It grows when the component is inserted. To change a plant, insert it again:
/// changing its fields in place does nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform)]
#[component(immutable, on_insert = insert)]
#[serde(from = "PlantFile")]
pub struct Plant {
    pub kind: PlantKind,
    /// Another number gives another plant of the same kind.
    pub seed: u32,
    /// In meters.
    pub height: f32,
    /// How wide the crown is, in meters.
    pub width: f32,
    /// How thick the trunk is: its radius in meters.
    pub trunk: f32,
    /// The part of the height below the crown, from 0 to 1.
    pub bare: f32,
    /// How far its top leans to the side, as a part of the height.
    pub lean: f32,
    /// How many boughs or leaves it has. Usual is 1.
    pub fullness: f32,
    pub leaf_color: Vec3,
    pub wood_color: Vec3,
    /// How much snow lies on it, from 0 to 1.
    pub snow: f32,
    /// How many flowers grow between leaves, from 0 to 1. Firs have none.
    pub blossoms: f32,
    pub blossom_color: Vec3,
    /// How far it sways. Usual is 1, and 0 stands still.
    pub wind: f32,
    /// The trunk stops what runs into it. Bushes never do.
    pub solid: bool,
    /// Drawn like a cartoon, see [`Surface::Toon`].
    pub toon: bool,
}

impl Default for Plant {
    fn default() -> Self {
        Self::fir()
    }
}

/// How a plant is read: what is missing depends on its kind.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PlantFile {
    kind: PlantKind,
    #[serde(deserialize_with = "given")]
    seed: Option<u32>,
    #[serde(deserialize_with = "given")]
    height: Option<f32>,
    #[serde(deserialize_with = "given")]
    width: Option<f32>,
    #[serde(deserialize_with = "given")]
    trunk: Option<f32>,
    #[serde(deserialize_with = "given")]
    bare: Option<f32>,
    #[serde(deserialize_with = "given")]
    lean: Option<f32>,
    #[serde(deserialize_with = "given")]
    fullness: Option<f32>,
    #[serde(deserialize_with = "given")]
    leaf_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    wood_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    snow: Option<f32>,
    #[serde(deserialize_with = "given")]
    blossoms: Option<f32>,
    #[serde(deserialize_with = "given")]
    blossom_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    wind: Option<f32>,
    #[serde(deserialize_with = "given")]
    solid: Option<bool>,
    #[serde(deserialize_with = "given")]
    toon: Option<bool>,
}

/// Files hold the value itself, without `Some`.
fn given<'de, T: Deserialize<'de>, D: Deserializer<'de>>(value: D) -> Result<Option<T>, D::Error> {
    T::deserialize(value).map(Some)
}

impl From<PlantFile> for Plant {
    fn from(file: PlantFile) -> Self {
        let usual = Self::of(file.kind);
        Self {
            kind: file.kind,
            seed: file.seed.unwrap_or(usual.seed),
            height: file.height.unwrap_or(usual.height),
            width: file.width.unwrap_or(usual.width),
            trunk: file.trunk.unwrap_or(usual.trunk),
            bare: file.bare.unwrap_or(usual.bare),
            lean: file.lean.unwrap_or(usual.lean),
            fullness: file.fullness.unwrap_or(usual.fullness),
            leaf_color: file.leaf_color.unwrap_or(usual.leaf_color),
            wood_color: file.wood_color.unwrap_or(usual.wood_color),
            snow: file.snow.unwrap_or(usual.snow),
            blossoms: file.blossoms.unwrap_or(usual.blossoms),
            blossom_color: file.blossom_color.unwrap_or(usual.blossom_color),
            wind: file.wind.unwrap_or(usual.wind),
            solid: file.solid.unwrap_or(usual.solid),
            toon: file.toon.unwrap_or(usual.toon),
        }
    }
}

impl Plant {
    /// The usual plant of a kind.
    pub fn of(kind: PlantKind) -> Self {
        match kind {
            PlantKind::Fir => Self::fir(),
            PlantKind::Leafy => Self::leafy(),
            PlantKind::Bush => Self::bush(),
        }
    }

    pub fn fir() -> Self {
        Self {
            kind: PlantKind::Fir,
            seed: 1,
            height: 4.4,
            width: 2.8,
            trunk: 0.15,
            bare: 0.14,
            lean: 0.0,
            fullness: 1.0,
            leaf_color: Vec3::new(0.105, 0.36, 0.085),
            wood_color: Vec3::new(0.165, 0.086, 0.046),
            snow: 0.0,
            blossoms: 0.0,
            blossom_color: Vec3::new(0.95, 0.42, 0.55),
            wind: 1.0,
            solid: true,
            toon: false,
        }
    }

    pub fn leafy() -> Self {
        Self {
            kind: PlantKind::Leafy,
            height: 3.8,
            width: 3.2,
            trunk: 0.20,
            bare: 0.34,
            leaf_color: Vec3::new(0.165, 0.44, 0.045),
            ..Self::fir()
        }
    }

    pub fn bush() -> Self {
        Self {
            kind: PlantKind::Bush,
            height: 1.0,
            width: 1.7,
            trunk: 0.0,
            bare: 0.0,
            leaf_color: Vec3::new(0.13, 0.42, 0.05),
            blossoms: 0.3,
            solid: false,
            ..Self::fir()
        }
    }

    /// The radius and height of an upright round shape that stops what runs
    /// into it. Low boughs of a fir give way a little.
    pub fn solid_size(&self) -> Option<(f32, f32)> {
        if !self.solid || self.kind == PlantKind::Bush {
            return None;
        }
        let low_boughs = self.kind == PlantKind::Fir && self.height * self.bare < 1.6;
        let boughs = if low_boughs { self.width * 0.27 } else { 0.0 };
        let radius = (self.trunk * 1.3).max(boughs);
        Some((radius, (self.height * 0.7).max(radius * 2.0)))
    }

    /// Within what can grow.
    fn sound(mut self) -> Self {
        self.height = self.height.clamp(0.1, 60.0);
        self.width = self.width.clamp(0.1, 60.0);
        self.trunk = self.trunk.clamp(0.005, 5.0);
        self.bare = self.bare.clamp(0.0, 0.85);
        self
    }
}

/// Which part of a [`Plant`] an entity below it is.
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlantPart {
    Trunk,
    Crown,
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Garden>();
}

/// The meshes of one part, and those for the low-poly look.
#[derive(Clone, Copy)]
struct Grown {
    full: Handle<Mesh>,
    plain: Handle<Mesh>,
}

#[derive(Clone)]
struct Kept {
    plant: Plant,
    trunk: Option<Grown>,
    crown: Grown,
}

/// Its color, whether it is drawn like a cartoon, and how far it sways.
type BarkLook = (Vec3, bool, f32);

/// Everything that grew so far, for the next plant with the same numbers.
#[derive(Resource, Default, Clone)]
pub struct Garden {
    shapes: Vec<Kept>,
    leaves: Vec<(LeafLook, Handle<Material>, Handle<Image>)>,
    woods: Vec<(BarkLook, Handle<Material>, [Handle<Image>; 2])>,
    /// Without and with the look of a cartoon.
    plain: [Option<Handle<Material>>; 2],
}

#[derive(Clone, Copy, PartialEq)]
struct LeafLook {
    needles: bool,
    color: Vec3,
    snow: f32,
    blossoms: f32,
    blossom_color: Vec3,
    wind: f32,
    toon: bool,
}

/// How far the top of a tree as tall as a house sways, in meters.
const SWAY: f32 = 0.05;

/// So many shapes or pictures are kept before unused ones are written over.
/// Pulling a slider makes a new one with every step.
const SPARE: usize = 16;

/// Runs as soon as the component is there, so plants also show in an editor
/// where no game runs.
fn insert(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    world
        .commands()
        .queue(move |world: &mut World| grow(world, entity));
}

fn grow(world: &mut World, entity: Entity) {
    let Some(plant) = world.get::<Plant>(entity).copied() else {
        return;
    };
    let children = world.get::<Children>(entity);
    let children: Vec<Entity> = children.map(|all| all.to_vec()).unwrap_or_default();
    let mut was_shown = false;
    for child in children {
        if world.get::<PlantPart>(child).is_some() {
            was_shown |= world.despawn(child);
        }
    }
    let plant = plant.sound();
    let mut garden = world.remove_resource::<Garden>().unwrap_or_default();
    let kept = garden.shape(world, &plant);
    let wood = garden.wood(world, (plant.wood_color, plant.toon, plant.wind));
    let leaves = garden.leaves(world, &plant);
    let mut materials = world.resource_mut::<Assets<Material>>();
    let plain =
        *garden.plain[plant.toon as usize].get_or_insert_with(|| materials.add(matte(plant.toon)));
    world.insert_resource(garden);
    let trunk = kept
        .trunk
        .map(|grown| ("Trunk", PlantPart::Trunk, grown, wood));
    let crown = ("Crown", PlantPart::Crown, kept.crown, leaves);
    for (name, part, grown, material) in trunk.into_iter().chain([crown]) {
        if was_shown {
            Uploads::hurry(world, [grown.full, grown.plain]);
        }
        world.spawn((
            Name::new(name),
            part,
            MeshRenderer {
                mesh: grown.full,
                material,
            },
            LowPoly {
                mesh: grown.plain,
                material: plain,
                distance: 0.0,
            },
            ChildOf(entity),
        ));
    }
}

/// What bark and leaves are painted on.
fn matte(toon: bool) -> Material {
    if !toon {
        return Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.9);
    }
    let mut material = Material::toon(Vec4::ONE);
    // Neither shines.
    material.params.z = 0.0;
    material.params.w = 0.0;
    material
}

/// The trunk, if there is one, and the crown, each fine and plain.
type Meshes = (Option<[Mesh; 2]>, [Mesh; 2]);

fn meshes(plant: &Plant) -> Meshes {
    let wood = Shades::wood(plant.wood_color);
    let leaves = Shades::leaves(plant.leaf_color);
    match plant.kind {
        PlantKind::Fir => (
            Some([fir::trunk(plant), fir::plain_trunk(plant, &wood)]),
            [fir::crown(plant), fir::plain_crown(plant, &leaves)],
        ),
        kind => {
            let blossom = Shades::wood(plant.blossom_color);
            let plain = leafy::plain_crown(plant, &leaves, &blossom);
            let trunk = (kind == PlantKind::Leafy)
                .then(|| [leafy::trunk(plant), leafy::plain_trunk(plant, &wood)]);
            (trunk, [leafy::crown(plant), plain])
        }
    }
}

impl Garden {
    fn shape(&mut self, world: &mut World, plant: &Plant) -> Kept {
        // These change nothing about the shape.
        let key = Plant {
            wind: 0.0,
            solid: false,
            toon: false,
            ..*plant
        };
        if let Some(known) = self.shapes.iter().find(|kept| kept.plant == key) {
            return known.clone();
        }
        static KNOWN: Remembered<Plant, Meshes> = Remembered::new();
        let (trunk, crown) = KNOWN.get(key, || meshes(&key));
        // One that nothing shows any more, with the same parts.
        let mut spare = None;
        if self.shapes.len() >= SPARE {
            let used = used_meshes(world);
            spare = self.shapes.iter().position(|kept| {
                kept.trunk.is_some() == trunk.is_some() && !used.contains(&kept.crown.full)
            });
        }
        let old = spare.map(|index| self.shapes.swap_remove(index));
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut keep = |[full, plain]: [Mesh; 2], old: Option<Grown>| Grown {
            full: put(&mut meshes, full, old.map(|old| old.full)),
            plain: put(&mut meshes, plain, old.map(|old| old.plain)),
        };
        let old_trunk = old.as_ref().and_then(|old| old.trunk);
        let kept = Kept {
            plant: key,
            trunk: trunk.map(|trunk| keep(trunk, old_trunk)),
            crown: keep(crown, old.map(|old| old.crown)),
        };
        self.shapes.push(kept.clone());
        kept
    }

    fn leaves(&mut self, world: &mut World, plant: &Plant) -> Handle<Material> {
        let needles = plant.kind == PlantKind::Fir;
        let look = LeafLook {
            needles,
            color: plant.leaf_color,
            snow: plant.snow,
            blossoms: if needles { 0.0 } else { plant.blossoms },
            blossom_color: plant.blossom_color,
            wind: plant.wind,
            toon: plant.toon,
        };
        if let Some((_, material, _)) = self.leaves.iter().find(|(known, ..)| *known == look) {
            return *material;
        }
        let shades = Shades::leaves(look.color);
        static KNOWN: Remembered<LeafLook, Image> = Remembered::new();
        let picture = KNOWN.get(look, || match needles {
            true => paint::boughs(&shades, look.snow),
            false => paint::bunches(&shades, look.snow, look.blossoms, look.blossom_color),
        });
        let mut old = None;
        if self.leaves.len() >= SPARE {
            let used = used_materials(world);
            let spare = self.leaves.iter().position(|kept| !used.contains(&kept.1));
            old = spare.map(|index| self.leaves.swap_remove(index));
        }
        let images = &mut world.resource_mut::<Assets<Image>>();
        let image = put(images, picture, old.as_ref().map(|old| old.2));
        /// Low, or crowns get thin from afar.
        const CUTOUT: f32 = 0.35;
        let material = Material {
            texture: Some(image),
            transparency: Transparency::Cutout(CUTOUT),
            ..matte(look.toon)
        }
        .with_sway(look.wind.max(0.0) * SWAY);
        let materials = &mut world.resource_mut::<Assets<Material>>();
        let material = put(materials, material, old.map(|old| old.1));
        self.leaves.push((look, material, image));
        material
    }

    fn wood(&mut self, world: &mut World, look: BarkLook) -> Handle<Material> {
        let (color, toon, wind) = look;
        if let Some((_, material, _)) = self.woods.iter().find(|(known, ..)| *known == look) {
            return *material;
        }
        let mut old = None;
        if self.woods.len() >= SPARE {
            let used = used_materials(world);
            let spare = self.woods.iter().position(|kept| !used.contains(&kept.1));
            old = spare.map(|index| self.woods.swap_remove(index));
        }
        static KNOWN: Remembered<Vec3, (Image, Image)> = Remembered::new();
        let (bark, bumps) = KNOWN.get(color, || paint::bark(&Shades::wood(color)));
        let images = &mut world.resource_mut::<Assets<Image>>();
        let bark = put(images, bark, old.as_ref().map(|old| old.2[0]));
        let bumps = put(images, bumps, old.as_ref().map(|old| old.2[1]));
        // Nothing of it is cut out, but only what could be sways in the wind. It
        // leans as far as the crown around it.
        let material = Material {
            texture: Some(bark),
            normal_texture: Some(bumps),
            transparency: Transparency::Cutout(0.001),
            ..matte(toon)
        }
        .with_sway(wind.max(0.0) * SWAY);
        let materials = &mut world.resource_mut::<Assets<Material>>();
        let material = put(materials, material, old.map(|old| old.1));
        self.woods.push((look, material, [bark, bumps]));
        material
    }
}

/// Adds an asset, or writes it over one that is not needed any more.
fn put<T: Clone + Send + Sync + 'static>(
    assets: &mut Assets<T>,
    value: T,
    old: Option<Handle<T>>,
) -> Handle<T> {
    if let Some(old) = old {
        if let Some(place) = assets.get_mut(old) {
            *place = value;
            return old;
        }
    }
    assets.add(value)
}

fn used_meshes(world: &mut World) -> HashSet<Handle<Mesh>> {
    let mut shown = world.query::<&MeshRenderer>();
    shown.iter(world).map(|shown| shown.mesh).collect()
}

fn used_materials(world: &mut World) -> HashSet<Handle<Material>> {
    let mut shown = world.query::<&MeshRenderer>();
    shown.iter(world).map(|shown| shown.material).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(world: &mut World) -> Vec<(PlantPart, usize, usize)> {
        let mut parts = world.query::<(&PlantPart, &MeshRenderer, &LowPoly)>();
        let meshes = world.resource::<Assets<Mesh>>();
        let count = |mesh| meshes.get(mesh).unwrap().indices.len() / 3;
        let parts = parts.iter(world);
        parts
            .map(|(part, full, low)| (*part, count(full.mesh), count(low.mesh)))
            .collect()
    }

    #[test]
    fn plants_grow_in_two_parts_and_share_them() {
        let mut app = App::new();
        app.add_plugin(plugin);
        let world = &mut app.world;
        for plant in [Plant::fir(), Plant::leafy(), Plant::bush()] {
            let first = world.spawn(plant).id();
            let grown = parts(world);
            let expected = if plant.kind == PlantKind::Bush { 1 } else { 2 };
            assert_eq!(grown.len(), expected, "{:?}", plant.kind);
            for (part, full, low) in grown {
                println!(
                    "{:?} {part:?}: {full} triangles, {low} in low poly",
                    plant.kind
                );
                assert!(full < 9000 && low < 1500 && low > 20);
            }
            let kinds = world.resource::<Garden>().shapes.len();
            let second = world.spawn(plant).id();
            assert_eq!(world.resource::<Garden>().shapes.len(), kinds);
            // It stands on the ground and is as high as it says.
            let mut shown = world.query::<&MeshRenderer>();
            let meshes = world.resource::<Assets<Mesh>>();
            let points = shown
                .iter(world)
                .flat_map(|part| &meshes.get(part.mesh).unwrap().vertices);
            let high = points.fold(0.0f32, |high, point| high.max(point.position[1]));
            assert!(
                (high / plant.height - 1.0).abs() < 0.15,
                "{high} for {plant:?}"
            );
            // Growing again takes the old parts away.
            world.entity_mut(first).insert(Plant { seed: 9, ..plant });
            assert_eq!(parts(world).len(), expected * 2);
            world.despawn(first);
            world.despawn(second);
            assert!(parts(world).is_empty());
        }
    }

    #[test]
    fn pulling_a_slider_does_not_fill_the_memory() {
        let mut app = App::new();
        app.add_plugin(plugin);
        let world = &mut app.world;
        let entity = world.spawn(Plant::bush()).id();
        for step in 0..60 {
            let height = 1.0 + step as f32 * 0.01;
            world.entity_mut(entity).insert(Plant {
                height,
                ..Plant::bush()
            });
        }
        assert!(world.resource::<Garden>().shapes.len() <= SPARE + 1);
    }
}
