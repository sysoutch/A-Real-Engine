//! Vehicles made from a few numbers, without any model file.
//!
//! A [`Car`] and a [`Ship`] make their parts below their entity. The wheels of a
//! car are parts of their own: they roll and steer by themselves when the car
//! moves. A ship rocks on the waves of the water it lies in. Everything has a
//! version for the low-poly look, and vehicles with the same numbers share it.

mod car;
mod dice;
mod moving;
mod shape;
mod ship;

use std::collections::HashSet;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use real_engine::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

pub use moving::{Driven, DrivenWheel};
use shape::{Kit, Skin, SKINS};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum CarKind {
    /// Open, with free wheels, for one driver.
    Kart,
    /// A short car for the city.
    #[default]
    Small,
    /// Low and wide.
    Sports,
    /// High above the ground, with a spare wheel at the back.
    OffRoad,
    /// With an open bed for loads.
    Pickup,
    /// A tall box.
    Van,
}

impl CarKind {
    pub const ALL: [Self; 6] = [
        Self::Kart,
        Self::Small,
        Self::Sports,
        Self::OffRoad,
        Self::Pickup,
        Self::Van,
    ];
}

/// Stripes from the front to the back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Stripes {
    #[default]
    None,
    One,
    Two,
}

/// A car, which stands on the ground where its entity is and drives to
/// negative Z.
///
/// It is built when the component is inserted. To change a car, insert it again:
/// changing its fields in place does nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
// Its parts keep hard edges where they touch.
#[require(Transform, EdgeBlend { amount: 0.0 })]
#[component(immutable, on_insert = built)]
#[serde(from = "CarFile")]
pub struct Car {
    pub kind: CarKind,
    /// Another number gives other lamps, rims and small things.
    pub seed: u32,
    /// In meters, as all sizes.
    pub length: f32,
    pub width: f32,
    pub height: f32,
    /// How large the wheels are. Usual is 1.
    pub wheels: f32,
    pub color: Vec3,
    /// For stripes, the spoiler, and the seat and rims of a kart.
    pub accent: Vec3,
    pub stripes: Stripes,
    pub spoiler: bool,
    /// Bars on the roof with luggage.
    pub rack: bool,
    /// Stops what runs into it.
    pub solid: bool,
}

/// How a car is read: what is missing depends on its kind.
#[derive(Deserialize, Default)]
#[serde(default)]
struct CarFile {
    kind: CarKind,
    #[serde(deserialize_with = "given")]
    seed: Option<u32>,
    #[serde(deserialize_with = "given")]
    length: Option<f32>,
    #[serde(deserialize_with = "given")]
    width: Option<f32>,
    #[serde(deserialize_with = "given")]
    height: Option<f32>,
    #[serde(deserialize_with = "given")]
    wheels: Option<f32>,
    #[serde(deserialize_with = "given")]
    color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    accent: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    stripes: Option<Stripes>,
    #[serde(deserialize_with = "given")]
    spoiler: Option<bool>,
    #[serde(deserialize_with = "given")]
    rack: Option<bool>,
    #[serde(deserialize_with = "given")]
    solid: Option<bool>,
}

/// Files hold the value itself, without `Some`.
fn given<'de, T: Deserialize<'de>, D: Deserializer<'de>>(value: D) -> Result<Option<T>, D::Error> {
    T::deserialize(value).map(Some)
}

impl From<CarFile> for Car {
    fn from(file: CarFile) -> Self {
        let usual = Self::of(file.kind);
        Self {
            kind: file.kind,
            seed: file.seed.unwrap_or(usual.seed),
            length: file.length.unwrap_or(usual.length),
            width: file.width.unwrap_or(usual.width),
            height: file.height.unwrap_or(usual.height),
            wheels: file.wheels.unwrap_or(usual.wheels),
            color: file.color.unwrap_or(usual.color),
            accent: file.accent.unwrap_or(usual.accent),
            stripes: file.stripes.unwrap_or(usual.stripes),
            spoiler: file.spoiler.unwrap_or(usual.spoiler),
            rack: file.rack.unwrap_or(usual.rack),
            solid: file.solid.unwrap_or(usual.solid),
        }
    }
}

impl Default for Car {
    fn default() -> Self {
        Self::of(CarKind::default())
    }
}

impl Car {
    /// The usual car of a kind.
    pub fn of(kind: CarKind) -> Self {
        let (size, color, accent) = match kind {
            CarKind::Kart => ([2.0, 1.35, 1.05], [0.75, 0.03, 0.02], [0.95, 0.62, 0.03]),
            CarKind::Small => ([3.4, 1.65, 1.48], [0.10, 0.50, 0.55], [0.85, 0.83, 0.76]),
            CarKind::Sports => ([4.3, 1.92, 1.20], [0.80, 0.05, 0.02], [0.85, 0.85, 0.85]),
            CarKind::OffRoad => ([3.9, 1.85, 1.90], [0.16, 0.25, 0.09], [0.85, 0.83, 0.76]),
            CarKind::Pickup => ([5.0, 1.95, 1.80], [0.05, 0.16, 0.45], [0.85, 0.83, 0.76]),
            CarKind::Van => ([4.6, 1.90, 2.15], [0.90, 0.50, 0.04], [0.85, 0.83, 0.76]),
        };
        Self {
            kind,
            seed: 1,
            length: size[0],
            width: size[1],
            height: size[2],
            wheels: 1.0,
            color: color.into(),
            accent: accent.into(),
            stripes: match kind {
                CarKind::Sports => Stripes::Two,
                CarKind::Kart => Stripes::One,
                _ => Stripes::None,
            },
            spoiler: matches!(kind, CarKind::Sports | CarKind::Kart),
            rack: kind == CarKind::OffRoad,
            solid: true,
        }
    }

    /// A box that stops what runs into it: its size, and its middle.
    pub fn solid_size(&self) -> Option<(Vec3, Vec3)> {
        let size = Vec3::new(self.width, self.height * 0.88, self.length);
        self.solid.then_some((size, Vec3::Y * self.height * 0.56))
    }

    /// Within what can be built.
    fn sound(mut self) -> Self {
        self.length = self.length.clamp(0.8, 20.0);
        self.width = self.width.clamp(0.5, 6.0);
        self.height = self.height.clamp(0.4, 6.0);
        // Two wheels and their openings have to fit.
        self.wheels = self.wheels.clamp(0.6, 1.4);
        self
    }
}

/// A sailing ship, whose entity is at the height of the water. Its bow points
/// to negative Z.
///
/// It is built when the component is inserted. To change a ship, insert it
/// again: changing its fields in place does nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
// Its parts keep hard edges where they touch.
#[require(Transform, EdgeBlend { amount: 0.0 })]
#[component(immutable, on_insert = built)]
#[serde(default)]
pub struct Ship {
    /// Another number gives other planks and small things.
    pub seed: u32,
    /// Of the hull, in meters.
    pub length: f32,
    pub width: f32,
    /// One to three.
    pub masts: u32,
    /// On each side.
    pub cannons: u32,
    pub wood_color: Vec3,
    /// The band along the hull.
    pub accent: Vec3,
    pub sail_color: Vec3,
    /// How far the sails are let down, from 0 to 1.
    pub sails: f32,
    /// A black flag, and a skull on the largest sail.
    pub pirate: bool,
    /// How much it rocks. Usual is 1, and 0 lies still.
    pub rocking: f32,
    /// One can stand on its deck.
    pub solid: bool,
}

impl Default for Ship {
    fn default() -> Self {
        Self {
            seed: 1,
            length: 18.0,
            width: 5.4,
            masts: 3,
            cannons: 4,
            wood_color: Vec3::new(0.27, 0.125, 0.052),
            accent: Vec3::new(0.50, 0.035, 0.02),
            sail_color: Vec3::new(0.82, 0.74, 0.58),
            sails: 1.0,
            pirate: true,
            rocking: 1.0,
            solid: true,
        }
    }
}

impl Ship {
    fn sound(mut self) -> Self {
        self.length = self.length.clamp(5.0, 80.0);
        self.width = self.width.clamp(self.length * 0.18, self.length * 0.5);
        self.masts = self.masts.clamp(1, 3);
        self.cannons = self.cannons.min(12);
        self.sails = self.sails.clamp(0.0, 1.0);
        self
    }

    /// The decks and the hull, as few triangles to stand on and run into.
    pub fn solid_shape(&self) -> Option<(Vec<Vec3>, Vec<[u32; 3]>)> {
        self.solid.then(|| ship::solid(&self.sound()))
    }
}

/// Which part of a [`Car`] or a [`Ship`] an entity below it is.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub enum VehiclePart {
    /// Everything that moves with the vehicle.
    Body,
    Wheel {
        front: bool,
        left: bool,
        radius: f32,
        /// How far it is from the front to the back wheels.
        base: f32,
    },
    Steering,
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Garage>();
    app.add_systems(Stage::Update, (moving::roll, moving::rock));
}

/// The meshes of one part by what covers them, each fine and plain.
type Covers = Vec<(Skin, [Handle<Mesh>; 2])>;

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Car(Car),
    Ship(Ship),
}

/// All the parts of one vehicle: what they are, where, and their meshes.
type Parts = Vec<(VehiclePart, Transform, Covers)>;

/// Vehicles that are as many times their length away show their simple shapes.
const FAR: f32 = 14.0;

/// Everything that was built so far, for the next vehicle with the same numbers.
#[derive(Resource, Default)]
pub struct Garage {
    known: Vec<(Key, Parts)>,
    /// Meshes that nothing shows any more, to be written over.
    spare: Vec<Handle<Mesh>>,
    skins: Option<[[Handle<Material>; 2]; SKINS]>,
}

/// So many are kept before unused ones go. Pulling a slider makes a new one with
/// every step.
const SPARE: usize = 16;

/// Runs as soon as the component is there, so vehicles also show in an editor
/// where no game runs.
fn built(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    world
        .commands()
        .queue(move |world: &mut World| build(world, entity));
}

fn build(world: &mut World, entity: Entity) {
    let car = world.get::<Car>(entity).map(|car| Key::Car(car.sound()));
    let ship = world
        .get::<Ship>(entity)
        .map(|ship| Key::Ship(ship.sound()));
    let Some(key) = car.or(ship) else {
        return;
    };
    let children = world.get::<Children>(entity);
    let children: Vec<Entity> = children.map(|all| all.to_vec()).unwrap_or_default();
    for child in children {
        if world.get::<VehiclePart>(child).is_some() {
            world.despawn(child);
        }
    }
    let length = match &key {
        Key::Car(car) => car.length,
        Key::Ship(ship) => ship.length,
    };
    let mut garage = world.remove_resource::<Garage>().unwrap_or_default();
    let parts = garage.parts(world, key);
    let skins = *garage.skins.get_or_insert_with(|| skins(world));
    world.insert_resource(garage);
    // Far away the simple shapes are enough.
    let far = length * FAR;
    for (part, place, covers) in parts {
        let name = match part {
            VehiclePart::Body => "Body",
            VehiclePart::Steering => "Steering wheel",
            VehiclePart::Wheel {
                front: true,
                left: true,
                ..
            } => "Front left wheel",
            VehiclePart::Wheel { front: true, .. } => "Front right wheel",
            VehiclePart::Wheel { left: true, .. } => "Back left wheel",
            VehiclePart::Wheel { .. } => "Back right wheel",
        };
        let part = world
            .spawn((Name::new(name), part, place, ChildOf(entity)))
            .id();
        for (skin, [full, plain]) in covers {
            let [look, plain_look] = skins[skin as usize];
            world.spawn((
                Name::new(format!("{skin:?}")),
                MeshRenderer {
                    mesh: full,
                    material: look,
                },
                LowPoly {
                    mesh: plain,
                    material: plain_look,
                    distance: far,
                },
                ChildOf(part),
            ));
        }
    }
}

/// The materials, for the usual and for the low-poly look. Colors are in the
/// meshes, so all vehicles share them.
fn skins(world: &mut World) -> [[Handle<Material>; 2]; SKINS] {
    let skull = world.resource_mut::<Assets<Image>>().add(ship::skull());
    let mut materials = world.resource_mut::<Assets<Material>>();
    let lit = |metal, rough| Material::lit(Vec4::ONE).metallic_roughness(metal, rough);
    let plain = materials.add(lit(0.0, 0.75));
    let mut all = [[plain; 2]; SKINS];
    let mut put = |skin: Skin, material: Material, in_both: bool| {
        let material = materials.add(material);
        all[skin as usize] = [material, if in_both { material } else { plain }];
    };
    put(Skin::Paint, lit(0.0, 0.28), false);
    put(Skin::Matte, lit(0.0, 0.88), false);
    put(Skin::Metal, lit(0.85, 0.30), false);
    put(Skin::Glass, lit(0.75, 0.06), true);
    let mut lamp = lit(0.0, 0.2);
    lamp.emissive = Vec3::new(0.55, 0.52, 0.45);
    put(Skin::Lamp, lamp, true);
    let mut rear = lit(0.0, 0.2);
    rear.color = Vec4::new(0.65, 0.01, 0.01, 1.0);
    rear.emissive = Vec3::new(0.30, 0.003, 0.003);
    put(Skin::RearLamp, rear, true);
    let mut candle = lit(0.0, 0.4);
    candle.emissive = Vec3::new(0.75, 0.30, 0.06);
    put(Skin::Candle, candle, true);
    let mut cloth = lit(0.0, 0.95);
    cloth.double_sided = true;
    put(Skin::Cloth, cloth.clone(), true);
    // Only what could have holes moves in the wind.
    cloth.transparency = Transparency::Cutout(0.001);
    put(Skin::Flag, cloth.clone().with_sway(0.006), true);
    cloth.transparency = Transparency::Cutout(0.5);
    cloth.texture = Some(skull);
    put(Skin::Skull, cloth, true);
    all
}

impl Garage {
    fn parts(&mut self, world: &mut World, key: Key) -> Parts {
        if let Some((_, parts)) = self.known.iter().find(|(known, _)| *known == key) {
            return parts.clone();
        }
        if self.known.len() >= SPARE {
            let mut shown = world.query::<&MeshRenderer>();
            let used: HashSet<Handle<Mesh>> = shown.iter(world).map(|it| it.mesh).collect();
            self.known.retain(|(_, parts)| {
                let all = || parts.iter().flat_map(|(.., covers)| covers);
                let is_used = all().any(|(_, [full, _])| used.contains(full));
                if !is_used {
                    // The wheels of a car share theirs, which must not be given
                    // to two parts later.
                    let own: HashSet<Handle<Mesh>> =
                        all().flat_map(|(_, both)| both).copied().collect();
                    self.spare.extend(own);
                }
                is_used
            });
        }
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let spare = &mut self.spare;
        let mut put = |mesh: Mesh| {
            let old = spare.pop();
            if let Some((old, place)) = old.and_then(|old| Some((old, meshes.get_mut(old)?))) {
                *place = mesh;
                return old;
            }
            meshes.add(mesh)
        };
        let mut covers = |make: &dyn Fn(bool) -> Kit| -> Covers {
            let [full, plain] = [true, false].map(|fine| make(fine).done());
            let both = full.into_iter().zip(plain).enumerate();
            both.filter(|(_, (full, _))| !full.indices.is_empty())
                .map(|(skin, (full, plain))| (shape::ALL[skin], [put(full), put(plain)]))
                .collect()
        };
        let mut parts: Parts = Vec::new();
        match key {
            Key::Ship(ship) => {
                let body = covers(&|fine| ship::build(&ship, fine));
                parts.push((VehiclePart::Body, Transform::default(), body));
            }
            Key::Car(car) => {
                let plan = car::Plan::of(&car);
                let body = covers(&|fine| car::body(&car, &plan, fine));
                parts.push((VehiclePart::Body, Transform::default(), body));
                let wheel = covers(&|fine| car::wheel(&car, &plan, fine));
                for (front, axle) in [(true, plan.axles[0]), (false, plan.axles[1])] {
                    for left in [true, false] {
                        let side = if left { -1.0 } else { 1.0 };
                        let place = Vec3::new(plan.track * side, plan.radius, axle);
                        let part = VehiclePart::Wheel {
                            front,
                            left,
                            radius: plan.radius,
                            base: plan.axles[1] - plan.axles[0],
                        };
                        let place = Transform::from_translation(place)
                            .with_rotation(moving::wheel_turn(left, 0.0, 0.0));
                        parts.push((part, place, wheel.clone()));
                    }
                }
                if car.kind == CarKind::Kart {
                    let (at, turn) = car::steering_place(&car, &plan);
                    let place = Transform::from_translation(at).with_rotation(turn);
                    parts.push((VehiclePart::Steering, place, covers(&car::steering)));
                }
            }
        }
        self.known.push((key, parts.clone()));
        parts
    }
}

#[cfg(test)]
mod tests;
