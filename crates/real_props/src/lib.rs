//! Things for games made from a few numbers, without any model file: crates,
//! chests, doors, rocks and more.
//!
//! A [`Prop`] makes its parts below its entity. Lids, doors and shutters are
//! parts of their own and move when [`Prop::open`] changes. Everything has a
//! version for the low-poly look, and things with the same numbers share it.

mod build;
mod figure;
mod grown;
mod labels;
mod metal;
mod shade;
mod shape;
mod stone;
mod surface;
mod topping;
mod wood;

use std::collections::HashSet;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use real_engine::model::{Model, ModelNode};
use real_engine::prelude::*;
use serde::{Deserialize, Deserializer, Serialize};

pub use build::{Motion, Solid};
pub use figure::{Figure, FigureKind, FigurePart, Hair, Hat};
use shape::{Skin, SKINS};
pub use topping::Topping;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum PropKind {
    #[default]
    Crate,
    Chest,
    /// Of wood, with hoops.
    Barrel,
    /// A barrel of painted metal.
    Drum,
    /// Boards tied to logs, to float on water.
    Raft,
    /// A walk of boards on posts, along X.
    Jetty,
    /// A bare old tree.
    Trunk,
    Rock,
    /// Bricks with grass on top.
    Block,
    IceBlock,
    /// A broken column.
    Ruin,
    /// A fire bowl on bricks.
    Brazier,
    Torch,
    /// In an arch of stones.
    Door,
    /// With shutters, a roof and flowers.
    Window,
    /// Iron points on a beam.
    Spikes,
    Domino,
    /// Its entity is in its middle, so that it can turn.
    Coin,
}

impl PropKind {
    pub const ALL: [Self; 18] = [
        Self::Crate,
        Self::Chest,
        Self::Barrel,
        Self::Drum,
        Self::Raft,
        Self::Jetty,
        Self::Trunk,
        Self::Rock,
        Self::Block,
        Self::IceBlock,
        Self::Ruin,
        Self::Brazier,
        Self::Torch,
        Self::Door,
        Self::Window,
        Self::Spikes,
        Self::Domino,
        Self::Coin,
    ];

    /// What people read.
    pub fn name(self) -> &'static str {
        match self {
            Self::Crate => "Crate",
            Self::Chest => "Chest",
            Self::Barrel => "Barrel",
            Self::Drum => "Metal drum",
            Self::Raft => "Raft",
            Self::Jetty => "Jetty",
            Self::Trunk => "Bare tree",
            Self::Rock => "Rock",
            Self::Block => "Grass block",
            Self::IceBlock => "Ice block",
            Self::Ruin => "Ruin",
            Self::Brazier => "Fire bowl",
            Self::Torch => "Torch",
            Self::Door => "Door",
            Self::Window => "Window",
            Self::Spikes => "Spikes",
            Self::Domino => "Domino",
            Self::Coin => "Coin",
        }
    }
}

/// A thing for games. It stands on the ground where its entity is, and its front
/// is at negative Z.
///
/// It is built when the component is inserted. To change it, insert it again:
/// changing its fields in place does nothing. If only `open` differs, its lid or
/// door moves there.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
// Its parts keep hard edges where they touch.
#[require(Transform, EdgeBlend { amount: 0.0 })]
#[component(immutable, on_insert = built)]
#[serde(from = "PropFile")]
pub struct Prop {
    pub kind: PropKind,
    /// Another number gives other boards, cracks and small things.
    pub seed: u32,
    /// Width, height and depth in meters.
    pub size: Vec3,
    pub color: Vec3,
    /// For the second material, such as hoops, inner boards or grass.
    pub accent: Vec3,
    /// How many boards, rows of bricks or points it has. A block with 0 has as many
    /// as fit. For a domino, its upper number.
    pub parts: u32,
    /// How many hoops, bars, posts or bricks in a row it has. For a domino, its lower number.
    pub bands: u32,
    /// With metal fittings. For a torch, with a holder for the wall.
    pub metal: bool,
    /// From new (0) to old (1): bare edges, scratches and rust.
    pub wear: f32,
    /// How much moss grows on it, from 0 to 1.
    pub moss: f32,
    /// How much of it is broken, from 0 to 1.
    pub broken: f32,
    /// From closed (0) to open (1), for things with a lid or a door. Spikes go
    /// into the ground.
    pub open: f32,
    /// Gold in a chest, water in a barrel, embers in a fire bowl, flowers at a
    /// window.
    pub filled: bool,
    /// What a block has on top. Its color is `accent`.
    pub top: Topping,
    /// How thick that is, in meters.
    pub thick: f32,
    /// How far it hangs down over the edges, from 0 to 1.
    pub hang: f32,
    /// How much grows or lies on it, from 0 to 1.
    pub tufts: f32,
    /// Without an edge on this side, where another block goes on: at negative X.
    pub join_left: bool,
    /// The same at positive X.
    pub join_right: bool,
    /// The same at negative Z.
    pub join_front: bool,
    /// The same at positive Z.
    pub join_back: bool,
    /// Stops what runs into it.
    pub solid: bool,
}

/// How a thing is read: what is missing depends on its kind.
#[derive(Deserialize, Default)]
#[serde(default)]
struct PropFile {
    kind: PropKind,
    #[serde(deserialize_with = "given")]
    seed: Option<u32>,
    #[serde(deserialize_with = "given")]
    size: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    accent: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    parts: Option<u32>,
    #[serde(deserialize_with = "given")]
    bands: Option<u32>,
    #[serde(deserialize_with = "given")]
    metal: Option<bool>,
    #[serde(deserialize_with = "given")]
    wear: Option<f32>,
    #[serde(deserialize_with = "given")]
    moss: Option<f32>,
    #[serde(deserialize_with = "given")]
    broken: Option<f32>,
    #[serde(deserialize_with = "given")]
    open: Option<f32>,
    #[serde(deserialize_with = "given")]
    filled: Option<bool>,
    #[serde(deserialize_with = "given")]
    top: Option<Topping>,
    #[serde(deserialize_with = "given")]
    thick: Option<f32>,
    #[serde(deserialize_with = "given")]
    hang: Option<f32>,
    #[serde(deserialize_with = "given")]
    tufts: Option<f32>,
    #[serde(deserialize_with = "given")]
    join_left: Option<bool>,
    #[serde(deserialize_with = "given")]
    join_right: Option<bool>,
    #[serde(deserialize_with = "given")]
    join_front: Option<bool>,
    #[serde(deserialize_with = "given")]
    join_back: Option<bool>,
    #[serde(deserialize_with = "given")]
    solid: Option<bool>,
}

/// Files hold the value itself, without `Some`.
fn given<'de, T: Deserialize<'de>, D: Deserializer<'de>>(value: D) -> Result<Option<T>, D::Error> {
    T::deserialize(value).map(Some)
}

impl From<PropFile> for Prop {
    fn from(file: PropFile) -> Self {
        let mut usual = Self::of(file.kind);
        if let (PropKind::Block, Some(top)) = (file.kind, file.top) {
            usual = usual.topped(top);
        }
        Self {
            kind: file.kind,
            seed: file.seed.unwrap_or(usual.seed),
            size: file.size.unwrap_or(usual.size),
            color: file.color.unwrap_or(usual.color),
            accent: file.accent.map_or(usual.accent, |color| {
                // A script or an assistant that changes only the topping leaves the
                // color of the one before.
                let is_of_another = |top: &Topping| color.abs_diff_eq(top.color(), 1e-3);
                match file.kind == PropKind::Block && Topping::ALL.iter().any(is_of_another) {
                    true => usual.accent,
                    false => color,
                }
            }),
            parts: file.parts.unwrap_or(usual.parts),
            bands: file.bands.unwrap_or(usual.bands),
            metal: file.metal.unwrap_or(usual.metal),
            wear: file.wear.unwrap_or(usual.wear),
            moss: file.moss.unwrap_or(usual.moss),
            broken: file.broken.unwrap_or(usual.broken),
            open: file.open.unwrap_or(usual.open),
            filled: file.filled.unwrap_or(usual.filled),
            top: file.top.unwrap_or(usual.top),
            thick: file.thick.unwrap_or(usual.thick),
            hang: file.hang.unwrap_or(usual.hang),
            tufts: file.tufts.unwrap_or(usual.tufts),
            join_left: file.join_left.unwrap_or(usual.join_left),
            join_right: file.join_right.unwrap_or(usual.join_right),
            join_front: file.join_front.unwrap_or(usual.join_front),
            join_back: file.join_back.unwrap_or(usual.join_back),
            solid: file.solid.unwrap_or(usual.solid),
        }
    }
}

impl Default for Prop {
    fn default() -> Self {
        Self::of(PropKind::default())
    }
}

/// Green that grows on stones.
pub(crate) const MOSS: Vec3 = Vec3::new(0.16, 0.36, 0.035);

impl Prop {
    /// The usual thing of a kind.
    pub fn of(kind: PropKind) -> Self {
        type Usual = ([f32; 3], [f32; 3], [f32; 3], [u32; 2]);
        let (size, color, accent, [parts, bands]): Usual = match kind {
            PropKind::Crate => (
                [1.0, 1.0, 1.0],
                [0.62, 0.33, 0.085],
                [0.34, 0.125, 0.035],
                [5, 1],
            ),
            PropKind::Chest => (
                [1.1, 0.9, 0.8],
                [0.52, 0.20, 0.035],
                [0.17, 0.21, 0.27],
                [3, 2],
            ),
            PropKind::Barrel => (
                [0.8, 1.0, 0.8],
                [0.50, 0.19, 0.04],
                [0.055, 0.06, 0.07],
                [14, 2],
            ),
            PropKind::Drum => (
                [0.6, 0.9, 0.6],
                [0.58, 0.022, 0.018],
                [0.80, 0.74, 0.62],
                [1, 2],
            ),
            PropKind::Raft => (
                [3.0, 0.5, 2.2],
                [0.42, 0.185, 0.055],
                [0.28, 0.10, 0.03],
                [8, 2],
            ),
            PropKind::Jetty => (
                [6.0, 2.6, 1.9],
                [0.46, 0.23, 0.075],
                [0.33, 0.16, 0.055],
                [22, 3],
            ),
            PropKind::Trunk => (
                [3.0, 4.0, 3.0],
                [0.20, 0.105, 0.052],
                [0.17, 0.25, 0.03],
                [5, 0],
            ),
            PropKind::Rock => (
                [1.2, 1.0, 1.2],
                [0.42, 0.45, 0.50],
                [0.16, 0.36, 0.035],
                [20, 0],
            ),
            PropKind::Block => (
                [3.2, 1.6, 3.2],
                [0.46, 0.47, 0.52],
                [0.17, 0.46, 0.025],
                [0, 0],
            ),
            PropKind::IceBlock => (
                [1.0, 1.0, 1.0],
                [0.10, 0.50, 0.80],
                [0.86, 0.93, 1.0],
                [5, 0],
            ),
            PropKind::Ruin => (
                [1.4, 2.4, 1.6],
                [0.45, 0.55, 0.55],
                [0.13, 0.32, 0.04],
                [3, 3],
            ),
            PropKind::Brazier => (
                [1.0, 1.4, 1.0],
                [0.42, 0.42, 0.45],
                [0.05, 0.055, 0.065],
                [3, 2],
            ),
            PropKind::Torch => (
                [0.3, 0.9, 0.5],
                [0.33, 0.13, 0.035],
                [0.62, 0.40, 0.16],
                [6, 2],
            ),
            PropKind::Door => (
                [1.8, 2.4, 0.55],
                [0.46, 0.025, 0.018],
                [0.47, 0.48, 0.52],
                [5, 11],
            ),
            PropKind::Window => (
                [1.9, 1.7, 0.9],
                [0.27, 0.075, 0.025],
                [0.035, 0.30, 0.46],
                [3, 2],
            ),
            PropKind::Spikes => (
                [2.0, 1.0, 0.5],
                [0.46, 0.19, 0.045],
                [0.75, 0.42, 0.03],
                [5, 1],
            ),
            PropKind::Domino => (
                [0.56, 1.0, 0.14],
                [0.80, 0.74, 0.60],
                [0.035, 0.03, 0.035],
                [5, 3],
            ),
            PropKind::Coin => (
                [0.9, 0.9, 0.14],
                [1.0, 0.44, 0.022],
                [1.0, 0.56, 0.05],
                [5, 1],
            ),
        };
        let (wear, moss) = match kind {
            PropKind::Drum => (0.45, 0.0),
            PropKind::Domino | PropKind::Coin | PropKind::IceBlock => (0.1, 0.0),
            PropKind::Ruin => (0.5, 0.75),
            PropKind::Block | PropKind::Brazier | PropKind::Trunk => (0.4, 0.5),
            PropKind::Rock | PropKind::Door => (0.4, 0.35),
            _ => (0.4, 0.0),
        };
        Self {
            kind,
            seed: 1,
            size: size.into(),
            color: color.into(),
            accent: accent.into(),
            parts,
            bands,
            metal: true,
            wear,
            moss,
            broken: 0.0,
            // Shutters are usually open.
            open: if kind == PropKind::Window { 1.0 } else { 0.0 },
            filled: !matches!(kind, PropKind::Barrel),
            top: Topping::Grass,
            thick: 0.26,
            hang: 0.5,
            tufts: 0.6,
            join_left: false,
            join_right: false,
            join_front: false,
            join_back: false,
            solid: !matches!(kind, PropKind::Coin),
        }
    }

    /// The same with another topping, in its usual color.
    pub fn topped(self, top: Topping) -> Self {
        Self {
            top,
            accent: top.color(),
            ..self
        }
    }

    /// Whether [`Self::open`] moves anything.
    pub fn opens(kind: PropKind) -> bool {
        matches!(
            kind,
            PropKind::Crate
                | PropKind::Chest
                | PropKind::Barrel
                | PropKind::Door
                | PropKind::Window
                | PropKind::Spikes
        )
    }

    /// Within what can be built.
    fn sound(mut self) -> Self {
        let number = |value: f32, usual: f32| if value.is_finite() { value } else { usual };
        let size = self.size.to_array().map(|part| number(part, 1.0));
        self.size = Vec3::from(size).clamp(Vec3::splat(0.04), Vec3::splat(60.0));
        self.thick = number(self.thick, 0.26);
        self.parts = self.parts.min(60);
        self.bands = self.bands.min(60);
        for part in [
            &mut self.wear,
            &mut self.moss,
            &mut self.broken,
            &mut self.open,
            &mut self.hang,
            &mut self.tufts,
        ] {
            *part = number(*part, 0.0).clamp(0.0, 1.0);
        }
        self
    }

    /// What has to be built anew when it changes.
    fn key(self) -> Self {
        Self {
            open: 0.0,
            solid: true,
            ..self.sound()
        }
    }

    /// The thing as a model, which [`Model::to_bytes`] writes as a `.glb` file.
    /// Its lid or door is a part of its own. `low` gives the simple shapes for
    /// the low-poly look, in the same order.
    pub fn model(&self, low: bool) -> Model {
        let mut model = Model::default();
        let mut skins = [None; SKINS];
        for piece in build::pieces(&self.key()) {
            let parent = model.nodes.len();
            model.nodes.push(ModelNode {
                name: piece.name.into(),
                parent: None,
                transform: piece.motion.at(piece.place, self.sound().open),
                mesh: None,
                material: None,
            });
            for (skin, (full, plain)) in piece.meshes.into_iter().zip(piece.plain).enumerate() {
                if full.indices.is_empty() {
                    continue;
                }
                let skin = shape::ALL[skin];
                let mesh = if low { shown(plain) } else { full };
                let material = *skins[skin as usize].get_or_insert_with(|| {
                    model
                        .materials
                        .push(surface::saved(skin, low, &mut model.images));
                    model.materials.len() - 1
                });
                let name = format!("{} {skin:?}", piece.name);
                model.meshes.push((name.clone(), mesh));
                model.nodes.push(ModelNode {
                    name,
                    parent: Some(parent),
                    transform: Transform::default(),
                    mesh: Some(model.meshes.len() - 1),
                    material: Some(material),
                });
            }
        }
        model
    }
}

/// Files need at least one triangle, also where the simple shape has nothing.
fn shown(mut mesh: Mesh) -> Mesh {
    if mesh.indices.is_empty() {
        let corner = real_engine::render::Vertex::new(Vec3::ZERO, Vec3::Y, Vec2::ZERO);
        mesh.vertices = vec![corner; 3];
        mesh.indices = vec![0, 1, 2];
    }
    mesh
}

/// A part of a [`Prop`], which is an entity below it.
#[derive(Component, Debug, Clone, PartialEq)]
pub struct PropPart {
    pub motion: Motion,
    /// Where it is when closed.
    pub place: Vec3,
    /// What stops others, as seen from this part.
    pub solid: Vec<Solid>,
    /// How far open it is shown, and how far it shall be.
    now: f32,
    to: f32,
}

/// While a game runs, lids and doors move this fast: all the way in a second is 1.
const SPEED: f32 = 1.7;

/// There once time goes on. Without it, lids and doors are where they belong at once.
#[derive(Resource)]
struct Running;

pub fn plugin(app: &mut App) {
    app.world.init_resource::<Store>();
    app.add_systems(Stage::Update, (swing, figure::roll));
}

fn swing(
    mut commands: Commands,
    time: Res<Time>,
    running: Option<Res<Running>>,
    mut parts: Query<(&mut PropPart, &mut Transform)>,
) {
    if running.is_none() && time.delta > 0.0 {
        commands.insert_resource(Running);
    }
    for (mut part, mut place) in &mut parts {
        if part.now == part.to {
            continue;
        }
        let step = time.delta * SPEED;
        part.now += (part.to - part.now).clamp(-step, step);
        // Slow at the start and at the end.
        let soft = part.now * part.now * (3.0 - 2.0 * part.now);
        *place = part.motion.at(part.place, soft);
    }
}

/// The meshes of one part by what covers them, each fine and plain.
type Covers = Vec<(Skin, [Handle<Mesh>; 2])>;

#[derive(Clone)]
struct Built {
    name: &'static str,
    part: PropPart,
    covers: Covers,
}

/// Things that are as many times their size away show their simple shapes.
const FAR: f32 = 26.0;

/// Everything that was built so far, for the next thing with the same numbers.
#[derive(Resource, Default, Clone)]
pub struct Store {
    known: Vec<(Prop, Vec<Built>)>,
    figures: Vec<(Figure, figure::Covers)>,
    /// Meshes that nothing shows any more, to be written over.
    spare: Vec<Handle<Mesh>>,
    skins: [Option<[Handle<Material>; 2]>; SKINS],
}

impl Store {
    fn built(&mut self, world: &mut World, key: Prop) -> Vec<Built> {
        if let Some((_, built)) = self.known.iter().find(|(known, _)| *known == key) {
            return built.clone();
        }
        self.forget(world);
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let mut put = |mesh: Mesh| write(&mut meshes, &mut self.spare, mesh);
        let built: Vec<Built> = build::pieces(&key)
            .into_iter()
            .map(|piece| {
                let both = piece.meshes.into_iter().zip(piece.plain).enumerate();
                let covers = both
                    .filter(|(_, (full, _))| !full.indices.is_empty())
                    .map(|(skin, (full, plain))| (shape::ALL[skin], [put(full), put(shown(plain))]))
                    .collect();
                Built {
                    name: piece.name,
                    part: PropPart {
                        motion: piece.motion,
                        place: piece.place,
                        solid: piece.solid,
                        now: 0.0,
                        to: 0.0,
                    },
                    covers,
                }
            })
            .collect();
        self.known.push((key, built.clone()));
        built
    }

    fn figure(&mut self, world: &mut World, key: Figure) -> figure::Covers {
        if let Some((_, covers)) = self.figures.iter().find(|(known, _)| *known == key) {
            return covers.clone();
        }
        self.forget(world);
        let mut meshes = world.resource_mut::<Assets<Mesh>>();
        let both = figure::meshes(&key).into_iter();
        let covers: figure::Covers = both
            .map(|(skin, both)| {
                (
                    skin,
                    both.map(|mesh| write(&mut meshes, &mut self.spare, mesh)),
                )
            })
            .collect();
        self.figures.push((key, covers.clone()));
        covers
    }

    /// Gives the meshes of what nothing shows any more to the next ones.
    fn forget(&mut self, world: &mut World) {
        if self.known.len() + self.figures.len() < SPARE {
            return;
        }
        let mut shown = world.query::<&MeshRenderer>();
        let used: HashSet<Handle<Mesh>> = shown.iter(world).map(|it| it.mesh).collect();
        let mut spare = Vec::new();
        let mut keep = |covers: Vec<[Handle<Mesh>; 2]>| {
            let is_used = covers.iter().any(|[full, _]| used.contains(full));
            if !is_used {
                spare.extend(covers.into_iter().flatten());
            }
            is_used
        };
        self.known.retain(|(_, built)| {
            let covers = built.iter().flat_map(|one| &one.covers);
            keep(covers.map(|(_, both)| *both).collect())
        });
        let figures = &mut self.figures;
        figures.retain(|(_, covers)| keep(covers.iter().map(|(_, both)| *both).collect()));
        self.spare.extend(spare);
    }
}

/// Puts a mesh in the place of one that is not needed any more.
fn write(meshes: &mut Assets<Mesh>, spare: &mut Vec<Handle<Mesh>>, mesh: Mesh) -> Handle<Mesh> {
    if let Some(old) = spare.pop() {
        if let Some(place) = meshes.get_mut(old) {
            *place = mesh;
            return old;
        }
    }
    meshes.add(mesh)
}

/// So many are kept before unused ones go. Pulling a slider makes a new one with
/// every step.
const SPARE: usize = 24;

/// What an entity shows now, to see whether only its door moves.
#[derive(Component, Clone, Copy, PartialEq)]
struct Shown(Prop);

/// Runs as soon as the component is there, so things also show in an editor
/// where no game runs.
fn built(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    world
        .commands()
        .queue(move |world: &mut World| build_entity(world, entity));
}

fn build_entity(world: &mut World, entity: Entity) {
    let Some(prop) = world.get::<Prop>(entity).map(|prop| prop.sound()) else {
        return;
    };
    let key = Prop {
        solid: prop.solid,
        ..prop.key()
    };
    let children = world.get::<Children>(entity);
    let children: Vec<Entity> = children.map(|all| all.to_vec()).unwrap_or_default();
    let parts = children
        .into_iter()
        .filter(|child| world.get::<PropPart>(*child).is_some());
    let parts: Vec<Entity> = parts.collect();
    let is_running = world.contains_resource::<Running>();
    if world.get::<Shown>(entity) == Some(&Shown(key)) && !parts.is_empty() {
        for part in parts {
            let mut both = world.entity_mut(part);
            let Some(mut part) = both.get_mut::<PropPart>() else {
                continue;
            };
            part.to = prop.open;
            if !is_running {
                part.now = prop.open;
                let place = part.motion.at(part.place, prop.open);
                both.insert(place);
            }
        }
        return;
    }
    parts.into_iter().for_each(|part| {
        world.despawn(part);
    });
    let mut store = world.remove_resource::<Store>().unwrap_or_default();
    let built = store.built(world, prop.key());
    for (skin, _) in built.iter().flat_map(|one| &one.covers) {
        let known = &mut store.skins[*skin as usize];
        known.get_or_insert_with(|| surface::shared(world, *skin));
    }
    let skins = store.skins;
    world.insert_resource(store);
    // Far away the simple shapes are enough.
    let far = prop.size.max_element() * FAR;
    for Built {
        name,
        mut part,
        covers,
    } in built
    {
        (part.now, part.to) = (prop.open, prop.open);
        if !prop.solid {
            part.solid.clear();
        }
        let place = part.motion.at(part.place, prop.open);
        let part = world
            .spawn((Name::new(name), part, place, ChildOf(entity)))
            .id();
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
                    distance: far,
                },
                ChildOf(part),
            ));
        }
    }
    world.entity_mut(entity).insert(Shown(key));
}

#[cfg(test)]
mod tests;
