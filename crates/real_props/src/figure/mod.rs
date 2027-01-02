//! Figures with bones, made from a few numbers: people, a crab and a spiky ball.

mod beard;
mod body;
mod chaser;
mod crab;
pub(crate) mod dress;
mod field;
mod hair;
mod horse;
mod moves;
mod person;
mod wear;

use bevy_ecs::lifecycle::HookContext;
use bevy_ecs::prelude::*;
use bevy_ecs::world::DeferredWorld;
use real_engine::model::{Model, ModelNode};
use real_engine::prelude::*;
use real_engine::remembered::Remembered;
use real_engine::render::{Bone, BoneWeights, Skin as Bones};
use serde::{Deserialize, Serialize};

use person::tip as person_tip;

/// Where the rider of a horse sits, holds the reins and puts the right foot, on a horse
/// as it is described, from the ground below it.
pub const HORSE_PLACES: [Vec3; 3] = [horse::SEAT, horse::REINS, horse::STIRRUP];
/// Where its bone "Body" is, from there too.
pub const HORSE_BODY: Vec3 = horse::BODY;

use crate::shape::Skin;
use crate::{given, surface, Store};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum FigureKind {
    #[default]
    Person,
    Crab,
    /// A ball full of spikes, which rolls when it moves.
    Chaser,
    /// With a saddle, people can ride it.
    Horse,
}

impl FigureKind {
    pub const ALL: [Self; 4] = [Self::Person, Self::Crab, Self::Chaser, Self::Horse];

    /// What people read.
    pub fn name(self) -> &'static str {
        match self {
            Self::Person => "Person",
            Self::Crab => "Crab",
            Self::Chaser => "Spiky ball",
            Self::Horse => "Horse",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Hair {
    None,
    #[default]
    Short,
    Long,
    /// Tied together at the back.
    Tail,
    Curly,
    /// To the chin, with a fringe.
    Bob,
    /// In a knot on top of the head.
    Bun,
    /// A large wave over the forehead.
    Quiff,
}

/// Hair on a face, in the color and the look of the hair on the head.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Beard {
    #[default]
    None,
    /// Not shaved for a few days.
    Stubble,
    /// Over the lip, with ends that turn up.
    Mustache,
    /// Around the chin, with a mustache.
    Goatee,
    /// From the ears down the cheeks, with a bare chin.
    Sideburns,
    Full,
    /// Down to the chest.
    Long,
    /// Full, with a braid at the chin.
    Braided,
}

/// What locks of hair are made of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum HairLook {
    /// Large, smooth locks that end in points.
    #[default]
    Cartoon,
    /// Many strips with painted strands on them.
    Stylized,
    /// Single hairs that lie along thin locks, drawn in layers like fur.
    Realistic,
    /// Few flat sides. The low-poly look of a game shows all hair like that.
    LowPoly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Hat {
    #[default]
    None,
    /// With a peak.
    Cap,
    Straw,
    /// Of a wizard.
    Pointed,
    /// Pushed up over the forehead. Its color is the one of the glasses.
    Goggles,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Bag {
    #[default]
    None,
    /// With a rolled blanket on top.
    Backpack,
    /// At the hip, on a strap over the shoulder.
    Satchel,
}

/// A figure with bones, which stands on the ground where its entity is and looks
/// to negative Z.
///
/// An `AnimationPlayer` on the same entity moves it. Its `model` is the name of the
/// kind. Person knows Idle, Walk, Run, Jump, Cheer, Sit, Wave, Swim, Float,
/// Climb and Ride, Crab knows Idle, Walk and Snap, and Horse knows Idle, Walk, Trot, Gallop,
/// Graze and Jump.
///
/// It is built when the component is inserted. To change it, insert it again:
/// changing its fields in place does nothing.
#[derive(Component, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[require(Transform, EdgeBlend { amount: 0.0 })]
#[component(immutable, on_insert = built)]
#[serde(from = "FigureFile")]
pub struct Figure {
    pub kind: FigureKind,
    /// Another number gives other locks and bumps.
    pub seed: u32,
    /// In meters, with a cap.
    pub height: f32,
    /// How stout a person is. Usual is 1.
    pub width: f32,
    /// How large the head of a person is, or the claws of a crab. Usual is 1.
    pub head: f32,
    /// Of the skin or the shell.
    pub color: Vec3,
    /// Spikes, tips and the belly. People do not have any.
    pub accent: Vec3,
    pub hair: Hair,
    pub hair_look: HairLook,
    pub beard: Beard,
    pub hair_color: Vec3,
    pub hat: Hat,
    pub hat_color: Vec3,
    pub shirt: Vec3,
    /// Long ones.
    pub sleeves: bool,
    pub trousers: Vec3,
    /// Also for belts and straps.
    pub shoes: Vec3,
    /// Up to below the knees.
    pub boots: bool,
    pub vest: bool,
    pub vest_color: Vec3,
    pub scarf: bool,
    pub scarf_color: Vec3,
    pub bag: Bag,
    pub bag_color: Vec3,
    pub eyes: Vec3,
    pub freckles: bool,
    /// Shows a person's arms and nothing else, for views out of their own eyes.
    pub arms_only: bool,
}

/// How a figure is read: what is missing depends on its kind.
#[derive(Deserialize, Default)]
#[serde(default)]
struct FigureFile {
    kind: FigureKind,
    #[serde(deserialize_with = "given")]
    seed: Option<u32>,
    #[serde(deserialize_with = "given")]
    height: Option<f32>,
    #[serde(deserialize_with = "given")]
    width: Option<f32>,
    #[serde(deserialize_with = "given")]
    head: Option<f32>,
    #[serde(deserialize_with = "given")]
    color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    accent: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    hair: Option<Hair>,
    #[serde(deserialize_with = "given")]
    hair_look: Option<HairLook>,
    #[serde(deserialize_with = "given")]
    beard: Option<Beard>,
    #[serde(deserialize_with = "given")]
    hair_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    hat: Option<Hat>,
    #[serde(deserialize_with = "given")]
    hat_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    shirt: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    sleeves: Option<bool>,
    #[serde(deserialize_with = "given")]
    trousers: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    shoes: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    boots: Option<bool>,
    #[serde(deserialize_with = "given")]
    vest: Option<bool>,
    #[serde(deserialize_with = "given")]
    vest_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    scarf: Option<bool>,
    #[serde(deserialize_with = "given")]
    scarf_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    bag: Option<Bag>,
    #[serde(deserialize_with = "given")]
    bag_color: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    eyes: Option<Vec3>,
    #[serde(deserialize_with = "given")]
    freckles: Option<bool>,
    #[serde(deserialize_with = "given")]
    arms_only: Option<bool>,
}

impl From<FigureFile> for Figure {
    fn from(file: FigureFile) -> Self {
        let usual = Self::of(file.kind);
        Self {
            kind: file.kind,
            seed: file.seed.unwrap_or(usual.seed),
            height: file.height.unwrap_or(usual.height),
            width: file.width.unwrap_or(usual.width),
            head: file.head.unwrap_or(usual.head),
            color: file.color.unwrap_or(usual.color),
            accent: file.accent.unwrap_or(usual.accent),
            hair: file.hair.unwrap_or(usual.hair),
            hair_look: file.hair_look.unwrap_or(usual.hair_look),
            beard: file.beard.unwrap_or(usual.beard),
            hair_color: file.hair_color.unwrap_or(usual.hair_color),
            hat: file.hat.unwrap_or(usual.hat),
            hat_color: file.hat_color.unwrap_or(usual.hat_color),
            shirt: file.shirt.unwrap_or(usual.shirt),
            sleeves: file.sleeves.unwrap_or(usual.sleeves),
            trousers: file.trousers.unwrap_or(usual.trousers),
            shoes: file.shoes.unwrap_or(usual.shoes),
            boots: file.boots.unwrap_or(usual.boots),
            vest: file.vest.unwrap_or(usual.vest),
            vest_color: file.vest_color.unwrap_or(usual.vest_color),
            scarf: file.scarf.unwrap_or(usual.scarf),
            scarf_color: file.scarf_color.unwrap_or(usual.scarf_color),
            bag: file.bag.unwrap_or(usual.bag),
            bag_color: file.bag_color.unwrap_or(usual.bag_color),
            eyes: file.eyes.unwrap_or(usual.eyes),
            freckles: file.freckles.unwrap_or(usual.freckles),
            arms_only: file.arms_only.unwrap_or(usual.arms_only),
        }
    }
}

impl Default for Figure {
    fn default() -> Self {
        Self::of(FigureKind::default())
    }
}

impl Figure {
    /// The usual figure of a kind.
    pub fn of(kind: FigureKind) -> Self {
        let (height, color, accent) = match kind {
            FigureKind::Person => (1.8, [0.80, 0.46, 0.30], [0.80, 0.46, 0.30]),
            FigureKind::Crab => (0.8, [0.62, 0.040, 0.022], [0.86, 0.60, 0.36]),
            FigureKind::Chaser => (1.1, [0.115, 0.030, 0.190], [0.95, 0.30, 0.025]),
            FigureKind::Horse => (2.3, [0.340, 0.130, 0.045], [0.84, 0.80, 0.72]),
        };
        let horse = kind == FigureKind::Horse;
        let either = |of_horse: Vec3, usual: Vec3| if horse { of_horse } else { usual };
        Self {
            kind,
            seed: 1,
            height,
            width: 1.0,
            head: 1.0,
            color: color.into(),
            accent: accent.into(),
            hair: Hair::Short,
            hair_look: HairLook::Cartoon,
            beard: Beard::None,
            hair_color: either(
                Vec3::new(0.040, 0.020, 0.014),
                Vec3::new(0.070, 0.026, 0.016),
            ),
            hat: Hat::None,
            hat_color: Vec3::new(0.030, 0.30, 0.34),
            shirt: Vec3::new(0.66, 0.110, 0.070),
            sleeves: true,
            trousers: Vec3::new(0.075, 0.085, 0.105),
            shoes: Vec3::new(0.060, 0.075, 0.095),
            boots: false,
            vest: horse,
            vest_color: either(
                Vec3::new(0.260, 0.095, 0.035),
                Vec3::new(0.070, 0.180, 0.110),
            ),
            scarf: false,
            scarf_color: either(Vec3::new(0.085, 0.130, 0.360), Vec3::new(0.86, 0.34, 0.030)),
            bag: Bag::None,
            bag_color: Vec3::new(0.180, 0.200, 0.070),
            eyes: Vec3::new(0.210, 0.090, 0.025),
            freckles: false,
            arms_only: false,
        }
    }

    /// The same person dressed to go far: with goggles, a vest, a scarf, tall boots and a
    /// satchel. This is the hero of the demos.
    pub fn explorer(self) -> Self {
        Self {
            hair: Hair::Short,
            hair_color: Vec3::new(0.42, 0.115, 0.020),
            hat: Hat::Goggles,
            hat_color: Vec3::new(0.030, 0.30, 0.34),
            shirt: Vec3::new(0.66, 0.58, 0.44),
            sleeves: true,
            vest: true,
            vest_color: Vec3::new(0.170, 0.035, 0.150),
            scarf: true,
            scarf_color: Vec3::new(0.86, 0.34, 0.030),
            trousers: Vec3::new(0.030, 0.130, 0.135),
            shoes: Vec3::new(0.110, 0.055, 0.035),
            boots: true,
            bag: Bag::Satchel,
            bag_color: Vec3::new(0.330, 0.150, 0.055),
            eyes: Vec3::new(0.045, 0.250, 0.085),
            freckles: true,
            ..self
        }
    }

    /// Where its palm or sole is, from the bone of a forearm or shin with this name. For
    /// hands that are closed, it is the middle of what they hold.
    pub fn tip(&self, bone: &str) -> Option<Vec3> {
        match (self.kind, self.arms_only) {
            (FigureKind::Person, true) => person::grip(bone),
            (FigureKind::Person, false) => person_tip(bone),
            _ => None,
        }
    }

    /// Within what can be built.
    fn sound(mut self) -> Self {
        let usual = Self::of(self.kind);
        let number = |value: f32, usual: f32| if value.is_finite() { value } else { usual };
        self.height = number(self.height, usual.height).clamp(0.05, 50.0);
        self.width = number(self.width, 1.0).clamp(0.75, 1.6);
        self.head = number(self.head, 1.0).clamp(0.6, 1.5);
        self
    }

    /// What has to be built anew when it changes.
    fn key(self) -> Self {
        let sound = self.sound();
        Self {
            height: 1.0,
            // The bone of a head makes it larger.
            head: if self.kind == FigureKind::Person {
                1.0
            } else {
                sound.head
            },
            ..sound
        }
    }

    /// How many times as large as described it is.
    fn scale(&self) -> f32 {
        let tall = match self.kind {
            FigureKind::Person => person::TALL,
            FigureKind::Crab => crab::TALL,
            FigureKind::Chaser => chaser::TALL,
            FigureKind::Horse => horse::TALL,
        };
        self.sound().height / tall
    }

    fn body(&self, fine: bool) -> Vec<Covered> {
        let body = match self.kind {
            FigureKind::Person => person::build(self, fine),
            FigureKind::Crab => crab::build(self, fine),
            FigureKind::Chaser => chaser::build(self, fine),
            FigureKind::Horse => horse::build(self, fine),
        };
        let mut body = body.done(1.0);
        if self.arms_only && self.kind == FigureKind::Person {
            let is_arm = |bone: u16| {
                let name = person::BONES.get(bone as usize);
                name.is_some_and(|name| name.starts_with("Arm") || name.starts_with("Hand"))
            };
            for (_, mesh, weights) in &mut body {
                keep(mesh, weights, |own| {
                    let shares = own.bones.iter().zip(own.weights);
                    let (mut arm, mut all) = (0, 0);
                    for (bone, share) in shares {
                        all += share as u32;
                        arm += if is_arm(*bone) { share as u32 } else { 0 };
                    }
                    arm * 2 > all
                });
            }
            body.retain(|(_, mesh, _)| !mesh.indices.is_empty());
        }
        body
    }

    fn bones(&self) -> Vec<Joint> {
        let (names, parents, places): (Vec<&str>, Vec<Option<usize>>, Vec<Vec3>) = match self.kind {
            FigureKind::Person => (
                person::BONES.into(),
                person::PARENTS.into(),
                person::joints(self).into(),
            ),
            FigureKind::Crab => (
                crab::BONES.into(),
                crab::parents().into(),
                crab::joints().into(),
            ),
            FigureKind::Chaser => (
                chaser::BONES.into(),
                vec![None, None],
                vec![chaser::MIDDLE; 2],
            ),
            FigureKind::Horse => (
                horse::BONES.into(),
                horse::parents().into(),
                horse::joints().into(),
            ),
        };
        let all = names.into_iter().zip(parents).zip(places);
        all.map(|((name, parent), place)| Joint {
            name,
            parent,
            place,
        })
        .collect()
    }

    /// The figure as a model with bones and movements, which
    /// [`Model::to_bytes`] writes as a `.glb` file. `low` gives the simple shapes
    /// for the low-poly look, in the same order.
    pub fn model(&self, low: bool) -> Model {
        let own = self.key();
        let scale = self.scale();
        let mut model = Model::default();
        let bones = own.bones();
        for joint in &bones {
            let before = joint
                .parent
                .map_or(Vec3::ZERO, |parent| bones[parent].place);
            model.nodes.push(ModelNode {
                name: joint.name.into(),
                parent: joint.parent,
                transform: Transform::from_translation((joint.place - before) * scale)
                    .with_scale(Vec3::splat(self.bone_size(joint.name))),
                mesh: None,
                material: None,
            });
        }
        let plain = own.body(false);
        for (skin, full, weights) in own.body(true) {
            let (mut mesh, weights) = match low {
                true => {
                    let same = plain.iter().find(|(own, ..)| *own == skin);
                    let (_, mesh, weights) = same.cloned().unwrap_or((skin, full, weights));
                    (mesh, weights)
                }
                false => (full, weights),
            };
            for vertex in &mut mesh.vertices {
                vertex.position = (Vec3::from(vertex.position) * scale).to_array();
            }
            mesh.skin = Some(held(&bones, weights, scale));
            let name = format!("{skin:?}");
            let material = surface::saved_figure(skin, low, &mut model.images);
            model.materials.push(material);
            model.meshes.push((name.clone(), mesh));
            model.nodes.push(ModelNode {
                name,
                parent: None,
                transform: Transform::default(),
                mesh: Some(model.meshes.len() - 1),
                material: Some(model.materials.len() - 1),
            });
        }
        model.animations = self.clips(scale);
        dress::keep_what_shows(&mut model);
        model
    }

    /// Only what hangs on one bone, without any bones, around that bone.
    pub fn part(&self, bone: &str, low: bool) -> Model {
        let mut model = self.model(low);
        let Some(index) = model.nodes.iter().position(|node| node.name == bone) else {
            return Model::default();
        };
        let middle = model.nodes[index].transform.translation;
        for (_, mesh) in &mut model.meshes {
            let Some(skin) = mesh.skin.take() else {
                continue;
            };
            let is_own = |vertex: u32| skin.weights[vertex as usize].bones[0] as usize == index;
            let mut kept = Mesh::default();
            let mut known = std::collections::HashMap::new();
            for vertex in mesh.indices.iter().filter(|vertex| is_own(**vertex)) {
                let index = *known.entry(*vertex).or_insert_with(|| {
                    let mut own = mesh.vertices[*vertex as usize];
                    own.position = (Vec3::from(own.position) - middle).to_array();
                    kept.vertices.push(own);
                    kept.vertices.len() as u32 - 1
                });
                kept.indices.push(index);
            }
            *mesh = kept;
        }
        model.animations.clear();
        dress::keep_what_shows(&mut model);
        // A file must not contain meshes without anything in them.
        let mut left = 0;
        let places: Vec<Option<usize>> = model
            .meshes
            .iter()
            .map(|(_, mesh)| {
                left += usize::from(!mesh.indices.is_empty());
                (!mesh.indices.is_empty()).then(|| left - 1)
            })
            .collect();
        model.meshes.retain(|(_, mesh)| !mesh.indices.is_empty());
        for node in &mut model.nodes {
            node.mesh = node.mesh.and_then(|mesh| places[mesh]);
        }
        model.nodes.retain(|node| node.mesh.is_some());
        model
    }

    fn bone_size(&self, bone: &str) -> f32 {
        match self.kind == FigureKind::Person && bone == "Head" {
            true => self.sound().head,
            false => 1.0,
        }
    }

    fn clips(&self, scale: f32) -> Vec<(String, AnimationClip)> {
        match self.kind {
            FigureKind::Person => moves::person(scale),
            FigureKind::Crab => moves::crab(scale),
            FigureKind::Chaser => Vec::new(),
            FigureKind::Horse => moves::horse(scale),
        }
    }
}

struct Joint {
    name: &'static str,
    parent: Option<usize>,
    /// From the ground below the figure.
    place: Vec3,
}

type Covered = (Skin, Mesh, Vec<BoneWeights>);

/// Leaves out the triangles that do not hang on the wanted bones with all corners.
fn keep(mesh: &mut Mesh, weights: &mut Vec<BoneWeights>, wanted: impl Fn(&BoneWeights) -> bool) {
    let mut kept = Mesh::default();
    let mut held = Vec::new();
    let mut known = std::collections::HashMap::new();
    for corners in mesh.indices.as_chunks::<3>().0 {
        if !corners
            .iter()
            .all(|corner| wanted(&weights[*corner as usize]))
        {
            continue;
        }
        for corner in corners {
            let index = *known.entry(*corner).or_insert_with(|| {
                kept.vertices.push(mesh.vertices[*corner as usize]);
                held.push(weights[*corner as usize]);
                held.len() as u32 - 1
            });
            kept.indices.push(index);
        }
    }
    (*mesh, *weights) = (kept, held);
}

fn held(bones: &[Joint], weights: Vec<BoneWeights>, scale: f32) -> Bones {
    Bones {
        weights,
        bones: bones
            .iter()
            .map(|joint| Bone {
                name: joint.name.into(),
                bind: Mat4::from_translation(-joint.place * scale),
            })
            .collect(),
    }
}

/// A part of a [`Figure`], which is an entity below it.
#[derive(Component, Debug, Clone, Copy, PartialEq)]
pub struct FigurePart;

/// The ball of a chaser, which turns as far as it moves.
#[derive(Component)]
pub(crate) struct Rolls {
    /// Where the ball touches the ground, and how large it is.
    before: Option<Vec3>,
    radius: f32,
}

pub(crate) fn roll(world: &mut World) {
    let mut balls = world.query_filtered::<Entity, With<Rolls>>();
    let balls: Vec<Entity> = balls.iter(world).collect();
    for ball in balls {
        let place = real_engine::transform::world_matrix(world, ball);
        let (_, turn, at) = place.to_scale_rotation_translation();
        let size = place.y_axis.truncate().length();
        let Some(mut rolls) = world.get_mut::<Rolls>(ball) else {
            continue;
        };
        let moved = at - rolls.before.replace(at).unwrap_or(at);
        let radius = (rolls.radius * size).max(1e-3);
        let flat = moved.with_y(0.0);
        // Whoever is put somewhere else did not roll there.
        if flat.length() < 1e-5 || flat.length() > radius * 4.0 {
            continue;
        }
        let axis = Vec3::Y.cross(flat).normalize();
        let more = Quat::from_axis_angle(axis, flat.length() / radius);
        if let Some(mut own) = world.get_mut::<Transform>(ball) {
            // From the world into the space of what it belongs to.
            let above = turn * own.rotation.inverse();
            own.rotation = (above.inverse() * more * turn).normalize();
        }
    }
}

/// The meshes of a figure by what covers them, each fine and plain.
pub(crate) type Covers = Vec<(Skin, [Handle<Mesh>; 2])>;

fn built(mut world: DeferredWorld, context: HookContext) {
    let entity = context.entity;
    world
        .commands()
        .queue(move |world: &mut World| build_entity(world, entity));
}

fn build_entity(world: &mut World, entity: Entity) {
    let Some(figure) = world.get::<Figure>(entity).copied() else {
        return;
    };
    let children = world.get::<Children>(entity);
    let children: Vec<Entity> = children.map(|all| all.to_vec()).unwrap_or_default();
    for child in children {
        if world.get::<FigurePart>(child).is_some() {
            world.despawn(child);
        }
    }
    let own = figure.key();
    let mut store = world.remove_resource::<Store>().unwrap_or_default();
    let covers = store.figure(world, own);
    for (skin, _) in &covers {
        store.dress(world, *skin);
    }
    let skins = store.figure_skins;
    let coat = match figure.kind {
        FigureKind::Horse => store.coat(world),
        _ => None,
    };
    world.insert_resource(store);
    register(world, &figure);
    let size = Transform::default().with_scale(Vec3::splat(figure.scale()));
    let root = (Name::new("Figure"), FigurePart, size, ChildOf(entity));
    let root = world.spawn(root).id();
    let bones = own.bones();
    let mut entities: Vec<Entity> = Vec::new();
    for joint in &bones {
        let before = joint
            .parent
            .map_or(Vec3::ZERO, |parent| bones[parent].place);
        let place = Transform::from_translation(joint.place - before)
            .with_scale(Vec3::splat(figure.bone_size(joint.name)));
        let parent = joint.parent.map_or(root, |parent| entities[parent]);
        let bone = world.spawn((Name::new(joint.name), place, ChildOf(parent)));
        entities.push(bone.id());
    }
    if figure.kind == FigureKind::Chaser {
        world.entity_mut(entities[0]).insert(Rolls {
            before: None,
            radius: chaser::MIDDLE.y,
        });
    }
    for (skin, [full, plain]) in covers {
        let Some([look, plain_look]) = skins[skin as usize] else {
            continue;
        };
        let look = coat.filter(|_| skin == Skin::Soft).unwrap_or(look);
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
            ChildOf(root),
        ));
    }
}

/// Makes the movements of a kind known by their names, such as "Person#Walk".
fn register(world: &mut World, figure: &Figure) {
    let Some(mut clips) = world.get_resource_mut::<Assets<AnimationClip>>() else {
        return;
    };
    let kind = format!("{:?}#", figure.kind);
    if clips.names().iter().any(|name| name.starts_with(&kind)) {
        return;
    }
    for (name, clip) in figure.clips(1.0) {
        clips.add_named(format!("{kind}{name}"), clip);
    }
}

/// The meshes of a figure, ready to follow its bones.
pub(crate) fn meshes(key: &Figure) -> Vec<(Skin, [Mesh; 2])> {
    static KNOWN: Remembered<Figure, Vec<(Skin, [Mesh; 2])>> = Remembered::new();
    KNOWN.get(*key, || make_meshes(key))
}

fn make_meshes(key: &Figure) -> Vec<(Skin, [Mesh; 2])> {
    let bones = key.bones();
    let plain = key.body(false);
    let both = key.body(true).into_iter().map(|(skin, mut mesh, weights)| {
        mesh.skin = Some(held(&bones, weights, 1.0));
        let simple = plain.iter().find(|(own, ..)| *own == skin).cloned();
        let simple = simple.map_or(mesh.clone(), |(_, mut simple, weights)| {
            simple.skin = Some(held(&bones, weights, 1.0));
            simple
        });
        (skin, [mesh, simple])
    });
    both.collect()
}
