//! Finds out what a scene is made of, and what each of its things should become.

use std::collections::HashMap;

use real_animation::{AnimationPlayer, AnimationStates};
use real_engine::glam::Mat3;
use real_engine::prelude::*;
use real_paths::Pathway;
use real_physics::{BodyKind, RigidBody};
use real_plants::Plant;
use real_runtime::Fake3d;
use real_scene::{RawValue, Scene};
use real_script::Scripts;
use real_sprites::is_left_out;
use real_terrain::Terrain;

use super::super::prefab_of;
use super::FakeLook;
use crate::document::Id;
use crate::live::Shows;
use crate::workspace::{file_label, Workspace};

/// What a thing of a scene becomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Choice {
    /// Pictures from all around.
    Around,
    /// One picture that turns to the camera.
    Flat,
    /// It keeps its model.
    Stay,
}

impl Choice {
    pub const ALL: [Self; 3] = [Self::Around, Self::Flat, Self::Stay];

    pub fn label(self) -> &'static str {
        match self {
            Self::Around => "Fake 3D",
            Self::Flat => "Flat picture",
            Self::Stay => "Stays 3D",
        }
    }
}

/// One of the objects of a [`Group`].
#[derive(Debug, Clone)]
pub struct Thing {
    pub id: Id,
    /// How the sprite is turned and how large it is, compared to the object.
    pub turned: Vec3,
    pub scale: Vec3,
    /// How much higher it is than what is in the pictures.
    pub taller: f32,
    /// From the object to the world, without the place.
    pub matrix: Mat4,
}

/// Things that look the same and so share their pictures.
#[derive(Debug, Clone)]
pub struct Group {
    pub name: String,
    pub things: Vec<Thing>,
    /// The sprite also stands for the objects inside of these.
    pub with_inside: bool,
    /// In the pictures, in meters.
    pub size: Vec3,
    /// How large the first of them is in the scene, in meters.
    pub meters: f32,
    pub triangles: usize,
    pub choice: Choice,
    /// What the engine suggests, and why if it is not fake 3D.
    pub usual: Choice,
    pub why: Option<&'static str>,
    /// Figures can stand on it, see [`Group::suit`].
    pub standable: bool,
    /// The model or prefab that looks just like this, if there is one.
    pub same: Option<String>,
    /// What is photographed.
    pub scene: Scene,
    /// The animations that it plays. Empty if it does not move.
    pub used: Vec<String>,
    /// The plant that this is, if it is nothing else.
    plant: Option<Plant>,
    /// Where the camera of the scene is, seen from the first of the things: around in
    /// degrees.
    pub seen_from: f32,
}

impl Group {
    /// Pictures that are shown as they are do not lie quite where the thing is. That is
    /// seen where figures stand on it, so such things stay 3D in these looks.
    pub(super) fn suit(&mut self, look: FakeLook) {
        if !self.standable {
            return;
        }
        let was_usual = self.choice == self.usual;
        (self.usual, self.why) = match look {
            FakeLook::Smooth => (Choice::Around, None),
            FakeLook::PixelArt | FakeLook::OldGames => (
                Choice::Stay,
                Some("Pixel art is not exact enough for what stands on it"),
            ),
        };
        if was_usual {
            self.choice = self.usual;
        }
    }
}

/// Figures can stand on what is this wide on both sides. The camera comes close to that,
/// so it stays 3D if it is larger than the second.
const STANDABLE: f32 = 1.5;
const STANDABLE_LARGE: f32 = 5.0;
/// These are as wide, but nobody stands on them.
const NOT_STANDABLE: [&str; 7] = [
    "AnimationPlayer",
    "Car",
    "CarPhysics",
    "Figure",
    "PlanePhysics",
    "Plant",
    "Ship",
];
/// Whoever plays can walk around in larger things, or stands so close that one sees that
/// they are pictures.
const LARGE: f32 = 12.0;
/// A thing is far away if it is this many meters from the camera, and this many times as
/// far as it is large.
const FAR: f32 = 45.0;
const FAR_FOR_ITS_SIZE: f32 = 3.0;
/// Lower than this part of its width, something lies on the ground.
const FLAT: f32 = 0.15;
/// Pictures of something with fewer triangles would cost more than the thing itself.
const SIMPLE: usize = 64;
/// Floors, streets and platforms are wider than this and lower than that.
const FLOOR: f32 = 3.0;
const FLOOR_HEIGHT: f32 = 0.5;
/// Walls are longer than this and thinner than that.
const WALL: f32 = 4.0;
const WALL_THICKNESS: f32 = 0.6;
/// Parts that are at most so far apart are one thing.
const TOUCHING: f32 = 0.05;
/// Degrees between two views of something far away that need pictures of their own.
const SAME_SIDE: f32 = 30.0;
/// Plants whose shape differs less than this look alike once they are as large.
const SAME_SHAPE: f32 = 0.25;
/// What leans less than this is turned like the others, so that it shares their pictures.
const UPRIGHT: f32 = 0.97;

/// What does something of its own, so it cannot be part of the picture of another.
const LIVES: [&str; 10] = [
    "AnimationPlayer",
    "AnimationStates",
    "CarPhysics",
    "CharacterController",
    "NavAgent",
    "Networked",
    "PlanePhysics",
    "RigidBody",
    "Scripts",
    "Mount",
];

/// A box in the world.
#[derive(Debug, Clone, Copy)]
struct Space {
    low: Vec3,
    high: Vec3,
}

impl Space {
    fn around(points: impl Iterator<Item = Vec3>) -> Option<Self> {
        let mut points = points.filter(|point| point.is_finite());
        let first = points.next()?;
        let start = Self {
            low: first,
            high: first,
        };
        Some(points.fold(start, |space, point| Self {
            low: space.low.min(point),
            high: space.high.max(point),
        }))
    }

    fn size(&self) -> Vec3 {
        self.high - self.low
    }

    fn touches(&self, other: &Self) -> bool {
        self.low.cmple(other.high + TOUCHING).all() && other.low.cmple(self.high + TOUCHING).all()
    }
}

/// Whether all of them hang together.
fn is_one_piece(spaces: &[Space]) -> bool {
    let mut reached = vec![false; spaces.len()];
    let mut open = vec![0];
    while let Some(index) = open.pop() {
        if std::mem::replace(&mut reached[index], true) {
            continue;
        }
        let near = (0..spaces.len()).filter(|&other| spaces[index].touches(&spaces[other]));
        open.extend(near.filter(|&other| !reached[other]));
    }
    reached.iter().all(|reached| *reached)
}

/// How something of this size would best be shown, only by its shape.
fn by_shape(size: Vec3, distance: f32) -> (Choice, Option<&'static str>) {
    let wide = size.x.max(size.z);
    let largest = wide.max(size.y);
    if wide > FLOOR && size.y < FLOOR_HEIGHT || size.y < wide * FLAT {
        return (Choice::Stay, Some("It is flat already"));
    }
    if wide > WALL && size.x.min(size.z) < WALL_THICKNESS {
        return (Choice::Stay, Some("A wall is flat already"));
    }
    if largest > LARGE {
        return match distance > FAR && distance > largest * FAR_FOR_ITS_SIZE {
            true => (
                Choice::Flat,
                Some("It is far away, so one picture is enough"),
            ),
            false => (
                Choice::Stay,
                Some("It is so large that one comes too close"),
            ),
        };
    }
    (Choice::Around, None)
}

/// What is looked at while a scene is searched.
struct Search<'a> {
    workspace: &'a mut Workspace,
    tree: HashMap<Option<Id>, Vec<Id>>,
    /// The camera that the scene is seen with.
    eye: Option<Vec3>,
    found: Vec<Group>,
    keys: HashMap<String, usize>,
}

/// What the scene consists of, those that look the same together.
pub fn groups(workspace: &mut Workspace) -> Vec<Group> {
    let tree = workspace.document.tree();
    let ids = workspace.document.ids().iter().copied();
    let is_camera = |id: &Id| {
        let node = workspace.document.get(*id);
        node.is_some_and(|node| node.components.contains_key("Camera") && !node.is_off())
    };
    let eye = ids.clone().find(is_camera);
    let eye = eye.map(|id| workspace.document.world_matrix(id).w_axis.truncate());
    let roots = tree.get(&None).cloned().unwrap_or_default();
    let mut search = Search {
        workspace,
        tree,
        eye,
        found: Vec::new(),
        keys: HashMap::new(),
    };
    for id in roots {
        search.visit(id);
    }
    let mut found = share_plants(search.found);
    let order = |group: &Group| Choice::ALL.iter().position(|one| *one == group.usual);
    found.sort_by_key(|group| (order(group), group.name.to_lowercase()));
    found
}

/// Plants that differ only in how large they are share the pictures of the largest one.
/// A wood would otherwise need pictures of every single tree.
fn share_plants(groups: Vec<Group>) -> Vec<Group> {
    let (mut plants, mut found): (Vec<Group>, Vec<Group>) =
        groups.into_iter().partition(|group| group.plant.is_some());
    plants.sort_by(|a, b| b.meters.total_cmp(&a.meters));
    let first = found.len();
    for group in plants {
        let known = found[first..]
            .iter_mut()
            .find_map(|known| Some((stretch(known, &group)?, known)));
        let Some((stretch, known)) = known else {
            found.push(group);
            continue;
        };
        known
            .things
            .extend(group.things.into_iter().map(|thing| Thing {
                scale: thing.scale * stretch,
                taller: thing.taller * stretch.y,
                ..thing
            }));
    }
    found
}

/// How the pictures of a group have to be stretched to show another one, if they can.
fn stretch(shown: &Group, wanted: &Group) -> Option<Vec3> {
    let (a, b) = (shown.plant.as_ref()?, wanted.plant.as_ref()?);
    let alike = Plant {
        height: b.height,
        width: b.width,
        trunk: b.trunk,
        ..*a
    };
    let is_flat = shown.usual == Choice::Flat;
    let turned = (shown.seen_from - wanted.seen_from + 180.0).rem_euclid(360.0) - 180.0;
    if alike != *b
        || (shown.usual, shown.choice) != (wanted.usual, wanted.choice)
        || is_flat && turned.abs() > SAME_SIDE
    {
        return None;
    }
    let (high, wide) = (b.height / a.height, b.width / a.width);
    let is_same_shape = (wide / high).ln().abs() < SAME_SHAPE;
    (is_same_shape && high.is_finite()).then(|| Vec3::new(wide, high, wide))
}

impl Search<'_> {
    fn inside(&self, id: Id) -> Vec<Id> {
        let mut all = Vec::new();
        let mut open = self.tree.get(&Some(id)).cloned().unwrap_or_default();
        while let Some(id) = open.pop() {
            all.push(id);
            open.extend(self.tree.get(&Some(id)).into_iter().flatten());
        }
        all
    }

    /// The meshes of this object alone, with those that its prefab or the engine adds.
    fn meshes(&self, id: Id) -> Vec<Entity> {
        let world = &self.workspace.live.app.world;
        let mut open: Vec<Entity> = self.workspace.live.entity(id).into_iter().collect();
        let mut found = Vec::new();
        while let Some(entity) = open.pop() {
            let is_shown = world.get::<MeshRenderer>(entity).is_some_and(|renderer| {
                let mesh = world.resource::<Assets<Mesh>>().get(renderer.mesh);
                mesh.is_some_and(|mesh| !mesh.indices.is_empty())
            });
            if is_shown {
                found.push(entity);
            }
            let children = world.get::<Children>(entity).into_iter().flatten();
            open.extend(children.filter(|child| world.get::<Shows>(**child).is_none()));
        }
        found
    }

    /// The corners of the box around an object alone, in the world.
    fn corners(&mut self, id: Id) -> Vec<Vec3> {
        let Workspace { live, picker, .. } = &mut *self.workspace;
        let bounds = live
            .entity(id)
            .and_then(|entity| picker.whole(&live.app.world, entity));
        let matrix = self.workspace.placed(id).0;
        bounds.map_or(Vec::new(), |bounds| bounds.corners(matrix).to_vec())
    }

    fn visit(&mut self, id: Id) {
        let Some(node) = self.workspace.document.get(id).cloned() else {
            return;
        };
        if self.workspace.is_interface(id) {
            return;
        }
        let children = self.tree.get(&Some(id)).cloned().unwrap_or_default();
        let has_own = !self.meshes(id).is_empty();
        let inside: Vec<Id> = self.inside(id);
        let inside: Vec<Id> = inside
            .into_iter()
            .filter(|id| !self.meshes(*id).is_empty())
            .collect();
        if inside.is_empty() {
            if has_own {
                self.add(id, &node.name, false);
            }
            return;
        }
        let lives = |id: &Id| {
            let node = self.workspace.document.get(*id);
            node.is_some_and(|node| LIVES.iter().any(|name| node.components.contains_key(*name)))
        };
        let is_quiet = !self.inside(id).iter().any(lives);
        let mut parts = inside;
        if has_own {
            parts.push(id);
        }
        let spaces: Vec<Space> = parts
            .iter()
            .filter_map(|id| Space::around(self.corners(*id).into_iter()))
            .collect();
        // A field with trees on it is no thing, and neither are the walls of a house.
        let is_small = |space: &Space| by_shape(space.size(), 0.0).0 == Choice::Around;
        let whole = Space::around(spaces.iter().flat_map(|space| [space.low, space.high]));
        let is_thing = is_quiet && whole.as_ref().is_some_and(is_small) && is_one_piece(&spaces);
        if is_thing {
            self.add(id, &node.name, true);
            return;
        }
        if has_own {
            self.add(id, &node.name, false);
        }
        for child in children {
            self.visit(child);
        }
    }

    fn is_standable(&self, ids: &[Id], size: Vec3) -> bool {
        let moves_or_grows = |id: &Id| {
            let node = self.workspace.document.get(*id);
            node.is_some_and(|node| {
                let mut names = NOT_STANDABLE.iter();
                names.any(|name| node.components.contains_key(*name))
            })
        };
        size.x.min(size.z) >= STANDABLE && !ids.iter().any(moves_or_grows)
    }

    /// Why this has to stay 3D, whatever its shape is.
    fn reason(&self, id: Id, ids: &[Id]) -> Option<&'static str> {
        let world = &self.workspace.live.app.world;
        let entity = self.workspace.live.entity(id)?;
        let is_ground = |id: &Id| {
            let entity = self.workspace.live.entity(*id);
            entity.is_some_and(|entity| {
                world.get::<Terrain>(entity).is_some() || world.get::<Pathway>(entity).is_some()
            })
        };
        if ids.iter().any(is_ground) {
            return Some("It is the ground");
        }
        if let Some(body) = world.get::<RigidBody>(entity) {
            if body.kind == BodyKind::Dynamic && !body.lock_rotation.all() {
                let drives = ["CarPhysics", "PlanePhysics", "CharacterController"];
                let node = self.workspace.document.get(id)?;
                if !drives
                    .iter()
                    .any(|name| node.components.contains_key(*name))
                {
                    return Some("It can fall over and roll, and there are no pictures from below");
                }
            }
        }
        let materials = world.resource::<Assets<Material>>();
        for id in ids {
            for mesh in self.meshes(*id) {
                let renderer = world.get::<MeshRenderer>(mesh)?;
                let Some(material) = materials.get(renderer.material) else {
                    continue;
                };
                match material.surface {
                    Surface::Water => return Some("Water moves and mirrors"),
                    Surface::Grass => return Some("Grass moves in the wind"),
                    Surface::SnowIce | Surface::Ground => return Some("It is the ground"),
                    _ if material.transparency == Transparency::Blend => {
                        return Some("One can see through it")
                    }
                    _ => {}
                }
            }
            // Something inside of its prefab that has a life of its own.
            let root = self.workspace.live.entity(*id)?;
            let mut open: Vec<Entity> = vec![root];
            while let Some(part) = open.pop() {
                let has_life =
                    world.get::<Scripts>(part).is_some() || world.get::<RigidBody>(part).is_some();
                if part != root && has_life {
                    return Some("Parts of it move by themselves");
                }
                let children = world.get::<Children>(part).into_iter().flatten();
                open.extend(children.filter(|child| world.get::<Shows>(**child).is_none()));
            }
        }
        None
    }

    fn add(&mut self, id: Id, name: &str, with_inside: bool) {
        let Some(node) = self.workspace.document.get(id).cloned() else {
            return;
        };
        let (matrix, given_plain) = self.workspace.placed(id);
        let (scale, rotation, place) = matrix.to_scale_rotation_translation();
        let large = scale.y.abs();
        if !matrix.is_finite() || scale.abs().min_element() < 1e-4 {
            return;
        }
        // What leans is photographed as it lies there, and then not turned any more.
        let leans = (rotation * Vec3::Y).y < UPRIGHT;
        let lies = if leans { rotation } else { Quat::IDENTITY };
        let ratio = scale / large;
        let back = lies.inverse();
        // Along the axes of what lies there, which is exact for quarter turns.
        let axes = Mat3::from_quat(lies);
        let squares = Mat3::from_cols(
            axes.x_axis * axes.x_axis,
            axes.y_axis * axes.y_axis,
            axes.z_axis * axes.z_axis,
        );
        let grown = squares * (large / scale);
        let (y, x, z) = back.to_euler(EulerRot::YXZ);
        let photo = Mat4::from_scale_rotation_translation(ratio, lies, Vec3::ZERO);

        let mut ids = vec![id];
        if with_inside {
            ids.extend(self.inside(id));
        }
        let to_photo = photo * matrix.inverse();
        let corners: Vec<Vec3> = ids.iter().flat_map(|id| self.corners(*id)).collect();
        let points = corners
            .iter()
            .map(|point| to_photo.transform_point3(*point));
        let Some(space) = Space::around(points) else {
            return;
        };
        let size = space.size();
        let distance = self.eye.map_or(0.0, |eye| eye.distance(place));
        let (usual, why) = match self.reason(id, &ids) {
            Some(why) => (Choice::Stay, Some(why)),
            None => by_shape(size * large, distance),
        };
        let triangles = ids.iter().map(|id| self.triangles(*id)).sum();
        let standable = self.is_standable(&ids, size * large);
        let (usual, why) = match usual {
            Choice::Around if triangles < SIMPLE => (
                Choice::Stay,
                Some("It is so simple that pictures would cost more"),
            ),
            Choice::Around if standable && (size * large).max_element() > STANDABLE_LARGE => (
                Choice::Stay,
                Some("It is so large that one comes too close"),
            ),
            _ => (usual, why),
        };

        let mut scene = self.workspace.document.to_scene(Some(&[id]));
        if !with_inside {
            scene.entities.truncate(1);
        }
        for entity in &mut scene.entities {
            entity.components.retain(|name, _| !is_left_out(name));
        }
        let Some(root) = scene.entities.first_mut() else {
            return;
        };
        let changed = |name: &String| name != "Transform" && name != real_scene::OFF;
        let is_changed = root.components.keys().any(changed);
        let is_plain = (ratio - Vec3::ONE).abs().max_element() < 1e-3 && !leans;
        let is_same = !with_inside && !is_changed && is_plain && given_plain;
        let same = node.prefab.clone().filter(|_| is_same);
        root.name = None;
        root.components.remove(real_scene::OFF);
        let steady = |value: Vec3| (value * 1000.0).round() / 1000.0;
        let shown = Transform {
            translation: Vec3::ZERO,
            rotation: lies,
            scale: steady(ratio),
        };
        if let Ok(text) = RawValue::from_rust(&shown) {
            root.components.insert("Transform".into(), text);
        }
        let text = scene.to_ron().unwrap_or_default();
        let is_only = |name: &String| name == "Plant" || name == "Transform";
        let plant = scene.entities.first().filter(|root| {
            // Another shape or place than its own would stretch wrongly.
            scene.entities.len() == 1
                && is_plain
                && root.prefab.is_none()
                && root.components.keys().all(is_only)
        });
        let plant = plant.and_then(|root| root.components.get("Plant")?.into_rust().ok());
        let toward = self.eye.map_or(Vec3::Z, |eye| eye - place);
        let around = toward.x.atan2(toward.z);
        let front = match leans {
            true => 0.0,
            false => {
                let front = rotation * Vec3::Z;
                front.x.atan2(front.z)
            }
        };
        let seen_from = (around - front).to_degrees().rem_euclid(360.0);
        // A single picture only fits those that are seen from about the same side.
        let side = match usual {
            Choice::Flat => (seen_from / SAME_SIDE).round() as i32,
            _ => 0,
        };
        let key = format!("{usual:?} {side} {}", same.as_ref().unwrap_or(&text));
        let thing = Thing {
            id,
            turned: Vec3::new(x, y, z),
            scale: grown,
            taller: 1.0,
            matrix: Mat4::from_scale_rotation_translation(scale, rotation, Vec3::ZERO),
        };
        if let Some(known) = self.keys.get(&key) {
            self.found[*known].things.push(thing);
            return;
        }
        let name = match (name.trim(), &node.prefab) {
            ("", Some(prefab)) => file_label(prefab),
            ("", None) => "Object".into(),
            (name, _) => without_number(name).to_string(),
        };
        self.keys.insert(key, self.found.len());
        self.found.push(Group {
            name,
            things: vec![thing],
            with_inside,
            size,
            meters: size.max_element() * large,
            triangles,
            choice: self.chosen(id).unwrap_or(usual),
            standable: standable && usual == Choice::Around,
            usual,
            why,
            same,
            scene,
            used: self.animations(id),
            plant,
            seen_from,
        });
    }

    fn triangles(&self, id: Id) -> usize {
        let world = &self.workspace.live.app.world;
        let meshes = world.resource::<Assets<Mesh>>();
        let all = self.meshes(id).into_iter();
        let all = all.filter_map(|entity| meshes.get(world.get::<MeshRenderer>(entity)?.mesh));
        all.map(|mesh| mesh.indices.len() / 3).sum()
    }

    /// The animations that an object plays, itself or in its parts.
    fn animations(&self, id: Id) -> Vec<String> {
        let world = &self.workspace.live.app.world;
        let mut open: Vec<Entity> = self.workspace.live.entity(id).into_iter().collect();
        let mut found = Vec::new();
        while let Some(entity) = open.pop() {
            open.extend(world.get::<Children>(entity).into_iter().flatten());
            let Some(player) = world.get::<AnimationPlayer>(entity) else {
                continue;
            };
            found.push(player.clip.clone());
            let states = world.get::<AnimationStates>(entity);
            for state in states.iter().flat_map(|states| &states.states) {
                match state.clips.is_empty() {
                    true => found.push(state.name.clone()),
                    false => found.extend(state.clips.iter().map(|clip| clip.clip.clone())),
                }
            }
        }
        let short = |name: String| name.rsplit('#').next().unwrap_or_default().to_string();
        found.into_iter().map(short).collect()
    }

    /// What was chosen for it before.
    fn chosen(&self, id: Id) -> Option<Choice> {
        let fake: Fake3d = self.workspace.fake_of(id)?;
        if fake.sprite.is_empty() {
            return Some(Choice::Stay);
        }
        let mut known = self.workspace.known_sprites().iter();
        let (_, known) = known.find(|(file, _)| prefab_of(file) == fake.sprite)?;
        let recipe = known.recipe.as_ref().ok()?;
        Some(match recipe.views {
            Some(_) => Choice::Around,
            None => Choice::Flat,
        })
    }
}

/// "Tree 12" and "Tree (3)" are trees.
fn without_number(name: &str) -> &str {
    let is_end = |c: char| c.is_ascii_digit() || " ()_.".contains(c);
    let short = name.trim_end_matches(is_end);
    match short.is_empty() {
        true => name,
        false => short,
    }
}

#[cfg(test)]
impl Group {
    pub fn test(size: Vec3) -> Self {
        Self {
            name: "Test".into(),
            things: Vec::new(),
            with_inside: false,
            size,
            meters: size.max_element(),
            triangles: 100,
            choice: Choice::Around,
            usual: Choice::Around,
            why: None,
            standable: false,
            same: None,
            scene: Scene {
                version: real_scene::VERSION,
                environment: None,
                entities: Vec::new(),
            },
            used: Vec::new(),
            plant: None,
            seen_from: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn what_one_stands_on_is_no_pixel_art_unless_it_was_chosen() {
        let mut group = Group {
            standable: true,
            ..Group::test(Vec3::splat(2.0))
        };
        group.suit(FakeLook::PixelArt);
        assert_eq!(group.choice, Choice::Stay);
        assert!(group.why.is_some());
        group.suit(FakeLook::Smooth);
        assert_eq!(group.choice, Choice::Around);
        group.suit(FakeLook::PixelArt);
        group.choice = Choice::Around;
        group.suit(FakeLook::OldGames);
        assert_eq!(group.choice, Choice::Around);
    }

    use super::*;

    #[test]
    fn floors_walls_and_houses_stay() {
        let shape = |x, y, z, away| by_shape(Vec3::new(x, y, z), away).0;
        assert_eq!(shape(1.8, 1.9, 4.6, 8.0), Choice::Around);
        assert_eq!(shape(0.6, 1.8, 0.5, 80.0), Choice::Around);
        assert_eq!(shape(20.0, 0.2, 20.0, 8.0), Choice::Stay);
        assert_eq!(shape(6.0, 3.0, 0.2, 8.0), Choice::Stay);
        assert_eq!(shape(14.0, 9.0, 11.0, 20.0), Choice::Stay);
        assert_eq!(shape(14.0, 9.0, 11.0, 120.0), Choice::Flat);
    }

    #[test]
    fn a_wood_shares_the_pictures_of_its_largest_trees() {
        let tree = |height: f32, width: f32, seed: u32| {
            let plant = Plant {
                height,
                width,
                seed,
                ..Plant::default()
            };
            let mut group = Group::test(Vec3::new(width, height, width));
            group.plant = Some(plant);
            group.things.push(Thing {
                id: 1,
                turned: Vec3::ZERO,
                scale: Vec3::ONE,
                taller: 1.0,
                matrix: Mat4::IDENTITY,
            });
            group
        };
        let wood = vec![
            tree(4.0, 2.0, 1),
            tree(8.0, 4.0, 1),
            tree(6.0, 3.3, 1),
            // Much wider, and another one.
            tree(6.0, 6.0, 1),
            tree(6.0, 3.0, 2),
            Group::test(Vec3::ONE),
        ];
        let shared = share_plants(wood);
        assert_eq!(shared.len(), 4);
        let largest = shared.iter().find(|group| group.meters == 8.0).unwrap();
        assert_eq!(largest.things.len(), 3);
        assert!(largest.things.iter().any(|thing| thing.taller == 0.5));
    }

    #[test]
    fn numbers_do_not_make_other_things() {
        for name in ["Tree 12", "Tree (3)", "Tree"] {
            assert_eq!(without_number(name), "Tree");
        }
        assert_eq!(without_number("42"), "42");
    }

    #[test]
    fn what_hangs_together_is_one_piece() {
        let space = |x: f32| Space {
            low: Vec3::X * x,
            high: Vec3::X * x + 1.0,
        };
        assert!(is_one_piece(&[space(0.0), space(2.0), space(1.0)]));
        assert!(!is_one_piece(&[space(0.0), space(2.0)]));
    }
}
