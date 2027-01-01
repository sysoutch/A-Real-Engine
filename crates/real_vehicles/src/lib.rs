//! Vehicles made from a few numbers, without any model file.
//!
//! A [`Car`], an [`Airplane`] and a [`Ship`] make their parts below their entity.
//! The wheels of a car are parts of their own: they roll and steer by themselves
//! when the car moves. So are the propeller, the rudders and the wheels of an
//! airplane. A ship rocks on the waves of the water it lies in. Everything has a
//! version for the low-poly look, and vehicles with the same numbers share it.

mod airplane;
mod car;
// Needs a thread of its own, which browsers do not have.
#[cfg(not(target_arch = "wasm32"))]
mod clean;
mod flying;
mod moving;
mod picture;
mod shape;
mod ship;

use std::collections::HashSet;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use real_engine::prelude::*;
use real_engine::remembered::Remembered;
use real_engine::render::Uploads;
use serde::{Deserialize, Deserializer, Serialize};

pub use airplane::MovingKind;
pub use flying::Flown;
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

    /// Where the driver of an open car sits.
    pub fn seat(&self) -> Option<Vec3> {
        let car = self.sound();
        car::seat(&car, &car::Plan::of(&car))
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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AirplaneKind {
    /// Calm, with its wing on top and a cabin.
    #[default]
    Trainer,
    /// Quick and strong, with a glass bubble and wheels that go in.
    Stunt,
    /// Two wings with struts and wires, and an open cockpit.
    Biplane,
    /// Swept wings, two fins and no propeller.
    Jet,
}

impl AirplaneKind {
    pub const ALL: [Self; 4] = [Self::Trainer, Self::Stunt, Self::Biplane, Self::Jet];
}

/// An airplane, which stands on the ground where its entity is and flies to
/// negative Z. The entity is below the point where its weight rests.
///
/// It is built when the component is inserted. To change an airplane, insert it
/// again: changing its fields in place does nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
// Its parts keep hard edges where they touch.
#[require(Transform, EdgeBlend { amount: 0.0 })]
#[component(immutable, on_insert = built)]
#[serde(from = "AirplaneFile")]
pub struct Airplane {
    pub kind: AirplaneKind,
    /// From the nose to the tail, in meters.
    pub length: f32,
    /// From the tip of one wing to the other.
    pub span: f32,
    pub color: Vec3,
    /// For the nose, the rudder and stripes.
    pub accent: Vec3,
    /// One goes along the body, two around each wing.
    pub stripes: Stripes,
    /// Stops what runs into it. With a RigidBody, the plane bumps into things.
    pub solid: bool,
}

/// How an airplane is read: what is missing depends on its kind.
#[derive(Deserialize, Default)]
#[serde(default)]
struct AirplaneFile {
    kind: AirplaneKind,
    #[serde(deserialize_with = "given")]
    length: Option<f32>,
    #[serde(deserialize_with = "given")]
    span: Option<f32>,
    #[serde(deserialize_with = "given")]
    color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    accent: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    stripes: Option<Stripes>,
    #[serde(deserialize_with = "given")]
    solid: Option<bool>,
}

impl From<AirplaneFile> for Airplane {
    fn from(file: AirplaneFile) -> Self {
        let usual = Self::of(file.kind);
        Self {
            kind: file.kind,
            length: file.length.unwrap_or(usual.length),
            span: file.span.unwrap_or(usual.span),
            color: file.color.unwrap_or(usual.color),
            accent: file.accent.unwrap_or(usual.accent),
            stripes: file.stripes.unwrap_or(usual.stripes),
            solid: file.solid.unwrap_or(usual.solid),
        }
    }
}

impl Default for Airplane {
    fn default() -> Self {
        Self::of(AirplaneKind::default())
    }
}

impl Airplane {
    /// The usual airplane of a kind.
    pub fn of(kind: AirplaneKind) -> Self {
        let white = [0.82, 0.81, 0.77];
        let (size, color, accent, stripes) = match kind {
            AirplaneKind::Trainer => ([7.0, 9.6], white, [0.62, 0.04, 0.03], Stripes::One),
            AirplaneKind::Stunt => (
                [6.4, 7.4],
                [0.95, 0.56, 0.03],
                [0.03, 0.05, 0.13],
                Stripes::Two,
            ),
            AirplaneKind::Biplane => (
                [6.2, 7.8],
                [0.66, 0.05, 0.03],
                [0.85, 0.77, 0.58],
                Stripes::One,
            ),
            AirplaneKind::Jet => (
                [10.5, 7.6],
                [0.36, 0.42, 0.48],
                [0.06, 0.19, 0.45],
                Stripes::One,
            ),
        };
        Self {
            kind,
            length: size[0],
            span: size[1],
            color: color.into(),
            accent: accent.into(),
            stripes,
            solid: true,
        }
    }

    /// Boxes that stop what runs into it: the size and the middle of each.
    /// The first one has all of its weight.
    pub fn solid_boxes(&self) -> Vec<(Vec3, Vec3)> {
        match self.solid {
            true => airplane::solid(&self.sound()),
            false => Vec::new(),
        }
    }

    /// Where the middle of each wheel is, and how large it is, while the plane is
    /// level: left, right, and the small one.
    pub fn wheels(&self) -> [(Vec3, f32); 3] {
        let plan = airplane::Plan::of(&self.sound());
        let [left, right, small] = plan.wheels();
        [
            (left, plan.radius),
            (right, plan.radius),
            (small, plan.small_radius),
        ]
    }

    /// Where the pilot sits.
    pub fn seat(&self) -> Vec3 {
        airplane::Plan::of(&self.sound()).seat()
    }

    /// Within what can be built.
    fn sound(mut self) -> Self {
        self.length = self.length.clamp(1.0, 60.0);
        self.span = self.span.clamp(self.length * 0.4, self.length * 3.0);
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

    /// Where someone who steers stands, the middle of the wheel in front of them, and how
    /// large it is compared to a usual ship.
    pub fn helm(&self) -> (Vec3, Vec3, f32) {
        ship::at_helm(&self.sound())
    }

    /// The decks and the hull, as few triangles to stand on and run into.
    pub fn solid_shape(&self) -> Option<(Vec<Vec3>, Vec<[u32; 3]>)> {
        self.solid.then(|| ship::solid(&self.sound()))
    }
}

/// Which part of a [`Car`], an [`Airplane`] or a [`Ship`] an entity below it is.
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
    Propeller,
    /// What a quick propeller looks like.
    PropellerBlur,
    /// A flap or a rudder of an airplane, which turns around `axis`.
    Rudder {
        kind: MovingKind,
        axis: Vec3,
    },
    /// Holds a wheel of an airplane: left, right, and the small one. Around
    /// where it folds in.
    Leg {
        index: usize,
    },
    AirplaneWheel {
        index: usize,
        radius: f32,
        /// Where its leg folds in.
        hinge: Vec3,
    },
}

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Garage>();
    app.add_systems(Stage::Update, (moving::roll, moving::rock, flying::fly));
    #[cfg(not(target_arch = "wasm32"))]
    app.add_systems(Stage::PostUpdate, clean::tidy);
}

/// The meshes of one part by what covers them, each fine and plain.
type Covers = Vec<(Skin, [Handle<Mesh>; 2])>;

#[derive(Clone, Copy, PartialEq)]
enum Key {
    Car(Car),
    Ship(Ship),
    Airplane(Airplane),
}

/// All the parts of one vehicle: what they are, where, and their meshes.
type Parts = Vec<(VehiclePart, Transform, Covers)>;

/// Everything that was built so far, for the next vehicle with the same numbers.
#[derive(Resource, Default)]
pub struct Garage {
    known: Vec<(Key, Parts)>,
    /// Meshes that nothing shows any more, to be written over.
    spare: Vec<Handle<Mesh>>,
    /// Takes out in the background what nobody can see.
    #[cfg(not(target_arch = "wasm32"))]
    cleaning: clean::Cleaning,
    skins: [Option<[Handle<Material>; 2]>; SKINS],
    /// For everything in the low-poly look that only has a color.
    plain: Option<Handle<Material>>,
    /// The pictures that are in use, by their names.
    pictures: Vec<(&'static str, [Option<Handle<Image>>; 5])>,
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
    let airplane = world.get::<Airplane>(entity);
    let airplane = airplane.map(|plane| Key::Airplane(plane.sound()));
    let Some(key) = car.or(ship).or(airplane) else {
        return;
    };
    let children = world.get::<Children>(entity);
    let children: Vec<Entity> = children.map(|all| all.to_vec()).unwrap_or_default();
    let mut was_shown = false;
    for child in children {
        if world.get::<VehiclePart>(child).is_some() {
            was_shown |= world.despawn(child);
        }
    }
    let stands = match &key {
        Key::Airplane(plane) => Some(airplane::Plan::of(plane)),
        _ => None,
    }
    .map(|plan| flying::Stands {
        place: plan.stands(),
        folds: plan.folds,
    });
    if let Some(stands) = stands {
        world.entity_mut(entity).insert(stands);
    }
    let mut garage = world.remove_resource::<Garage>().unwrap_or_default();
    let parts = garage.parts(world, key);
    for (skin, _) in parts.iter().flat_map(|(.., covers)| covers) {
        garage.cover(world, *skin);
    }
    let skins = garage.skins;
    world.insert_resource(garage);
    if was_shown {
        let covers = parts.iter().flat_map(|(_, _, covers)| covers);
        Uploads::hurry(world, covers.flat_map(|(_, meshes)| *meshes));
    }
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
            VehiclePart::Propeller => "Propeller",
            VehiclePart::PropellerBlur => "Propeller blur",
            VehiclePart::Rudder { kind, .. } => match kind {
                MovingKind::Flap => "Flap",
                MovingKind::Aileron { left: true } => "Left aileron",
                MovingKind::Aileron { .. } => "Right aileron",
                MovingKind::Elevator => "Elevator",
                MovingKind::Rudder => "Rudder",
            },
            VehiclePart::Leg { .. } => "Leg",
            VehiclePart::AirplaneWheel { index: 0, .. } => "Left wheel",
            VehiclePart::AirplaneWheel { index: 1, .. } => "Right wheel",
            VehiclePart::AirplaneWheel { .. } => "Small wheel",
        };
        let is_blur = part == VehiclePart::PropellerBlur;
        let part = world
            .spawn((Name::new(name), part, place, ChildOf(entity)))
            .id();
        if let Some(stands) = &stands {
            let mut shown = flying::joined(&stands.place, &place);
            if is_blur {
                shown.scale = Vec3::splat(flying::HIDDEN);
            }
            world.entity_mut(part).insert((flying::Rest(place), shown));
        }
        for (skin, [full, plain]) in covers {
            let Some([look, plain_look]) = skins[skin as usize] else {
                continue;
            };
            world.spawn((
                Name::new(format!("{skin:?}")),
                MeshRenderer {
                    mesh: full,
                    material: look,
                },
                LowPoly {
                    mesh: plain,
                    material: plain_look,
                    // Only for the low-poly look, see `Prop`.
                    distance: 0.0,
                },
                ChildOf(part),
            ));
        }
    }
}

/// What a skin looks like without its pictures, and whether it is the same in the
/// low-poly look. Colors are in the meshes, so all vehicles share the materials.
fn material(skin: Skin) -> (Material, bool) {
    let lit = |metal, rough| Material::lit(Vec4::ONE).metallic_roughness(metal, rough);
    match skin {
        // Where these are metal is in their pictures: flakes, mesh and bolts.
        Skin::Paint => (lit(1.0, 0.36), false),
        Skin::Panel => (lit(0.0, 0.42), false),
        Skin::Fabric => (lit(0.0, 0.60), false),
        Skin::Matte => (lit(1.0, 0.95), false),
        Skin::Wood | Skin::Planks => (lit(0.0, 0.86), false),
        Skin::Metal => (lit(0.90, 0.44), false),
        Skin::Glass => (lit(0.75, 0.06), true),
        Skin::Lamp => {
            let mut lamp = lit(0.0, 0.2);
            lamp.emissive = Vec3::new(1.15, 1.09, 0.95);
            (lamp, true)
        }
        Skin::RearLamp => {
            let mut rear = lit(0.0, 0.2);
            rear.color = Vec4::new(0.72, 0.01, 0.01, 1.0);
            rear.emissive = Vec3::new(0.62, 0.006, 0.006);
            (rear, true)
        }
        Skin::Candle => {
            let mut candle = lit(0.0, 0.4);
            candle.emissive = Vec3::new(0.75, 0.30, 0.06);
            (candle, true)
        }
        Skin::Blur => {
            let mut blur = lit(0.0, 0.5);
            blur.color = Vec4::new(1.0, 1.0, 1.0, 0.16);
            blur.transparency = Transparency::Blend;
            blur.double_sided = true;
            (blur, true)
        }
        _ => {
            let mut cloth = lit(0.0, 0.95);
            cloth.double_sided = true;
            match skin {
                // Only what could have holes moves in the wind.
                Skin::Flag => {
                    cloth.transparency = Transparency::Cutout(0.001);
                    cloth = cloth.with_sway(0.006);
                }
                Skin::Skull => cloth.transparency = Transparency::Cutout(0.5),
                _ => {}
            }
            (cloth, true)
        }
    }
}

impl Garage {
    /// Makes the materials of a skin when something shows it for the first time: for
    /// the usual and for the low-poly look.
    fn cover(&mut self, world: &mut World, skin: Skin) {
        if self.skins[skin as usize].is_some() {
            return;
        }
        let (plain, in_both) = material(skin);
        let mut full = plain.clone();
        if skin == Skin::Skull {
            full.texture = Some(world.resource_mut::<Assets<Image>>().add(ship::skull()));
        }
        if let Some((name, draw)) = picture::drawing(skin) {
            let known = self.pictures.iter().find(|(own, _)| *own == name);
            let all = known.map(|(_, all)| *all).unwrap_or_else(|| {
                // Each world has its own, and only tests open many of them.
                static DRAWN: Remembered<&str, picture::Drawn> = Remembered::new();
                let drawn = DRAWN.get(name, draw);
                let mut images = world.resource_mut::<Assets<Image>>();
                let all = drawn
                    .all()
                    .map(|image| image.map(|image| images.add(image)));
                self.pictures.push((name, all));
                all
            });
            [
                full.texture,
                full.normal_texture,
                full.surface_texture,
                full.emissive_texture,
                full.height_texture,
            ] = all;
            if full.height_texture.is_some() {
                full.extra.y = picture::DEEP;
            }
        }
        if full.surface_texture.is_some() && !matches!(skin, Skin::Lamp | Skin::RearLamp) {
            full.color = Vec4::splat(1.0 / picture::LIGHT).with_w(1.0);
        }
        let plain = match (in_both, skin) {
            (true, Skin::Skull) => full.clone(),
            (true, _) => plain,
            // One for all that only have a color.
            (false, _) => Material::lit(Vec4::ONE).metallic_roughness(0.0, 0.75),
        };
        let mut materials = world.resource_mut::<Assets<Material>>();
        let full = materials.add(full);
        let plain = match in_both {
            true => materials.add(plain),
            false => *self.plain.get_or_insert_with(|| materials.add(plain)),
        };
        self.skins[skin as usize] = Some([full, plain]);
    }

    /// Whether what nobody can see is still being taken out of a vehicle. It
    /// looks the same before and after.
    pub fn is_cleaning(&self) -> bool {
        #[cfg(not(target_arch = "wasm32"))]
        return self.cleaning.is_busy();
        #[cfg(target_arch = "wasm32")]
        false
    }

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
            Key::Airplane(plane) => {
                let plan = airplane::Plan::of(&plane);
                let body = covers(&|fine| airplane::body(&plane, &plan, fine));
                parts.push((VehiclePart::Body, Transform::default(), body));
                if let Some(at) = plan.propeller() {
                    let at = Transform::from_translation(at);
                    let blades = covers(&|fine| airplane::propeller(&plane, &plan, fine));
                    parts.push((VehiclePart::Propeller, at, blades));
                    let blur = covers(&|fine| airplane::blur(&plan, fine));
                    parts.push((VehiclePart::PropellerBlur, at, blur));
                }
                for moving in airplane::moving_parts(&plan) {
                    let kit = covers(&|fine| airplane::moving_kit(&plane, &plan, &moving, fine));
                    let part = VehiclePart::Rudder {
                        kind: moving.kind,
                        axis: moving.axis,
                    };
                    parts.push((part, Transform::from_translation(moving.at), kit));
                }
                let large = covers(&|fine| airplane::wheel(&plan, false, fine));
                let small = covers(&|fine| airplane::wheel(&plan, true, fine));
                for (index, place) in plan.wheels().into_iter().enumerate() {
                    let hinge = airplane::leg_hinge(&plan, index);
                    let leg = covers(&|fine| airplane::leg(&plane, &plan, index, fine));
                    let at = Transform::from_translation(hinge);
                    parts.push((VehiclePart::Leg { index }, at, leg));
                    let (radius, wheel) = match index {
                        2 => (plan.small_radius, &small),
                        _ => (plan.radius, &large),
                    };
                    let part = VehiclePart::AirplaneWheel {
                        index,
                        radius,
                        hinge,
                    };
                    let at = Transform::from_translation(place);
                    parts.push((part, at, wheel.clone()));
                }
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
        #[cfg(not(target_arch = "wasm32"))]
        self.cleaning.ask(key);
        parts
    }
}

#[cfg(test)]
mod tests;
