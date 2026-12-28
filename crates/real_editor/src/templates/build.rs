//! The pieces that all game types are put together from: the level, the
//! player, the camera and what is drawn on top. A game says where things are
//! on a plan, and this decides what that means in 2D and in 3D. What things
//! look like is in `looks.rs`, what stands around a level in `scenery.rs`.

use real_tiles::TileMap;
use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

use real_engine::prelude::*;

use super::figure::{CAR_MIDDLE, CAR_SCALE_2D, CAR_SIZE};
use super::files;
use super::flat::{box_of, FIGURES};
use super::looks::Look;
use super::options::{Angle, Camera, Game, Language, Platform, Recipe};
use super::scene::{color, Object, Scene, Value};

const SCENE: &str = "scenes/main.scene.ron";
/// How far things reach towards the camera in a 3D world laid out from the
/// side.
const DEPTH: f32 = 4.0;
/// Height of the middle of a standing player above the ground.
pub(super) const PLAYER_HEIGHT: f32 = 1.02;
const ITEM_HEIGHT: f32 = 1.0;
const ITEM_SIZE: f32 = 0.5;
/// From the player to a camera with a fixed angle.
pub(super) const SIDE_OFFSET: Vec3 = Vec3::new(0.0, 2.5, 13.0);
pub(super) const TOP_OFFSET: Vec3 = Vec3::new(0.0, 18.0, 3.0);
const ISOMETRIC_OFFSET: Vec3 = Vec3::new(11.0, 13.0, 11.0);
/// The same for a level that goes to the right, so that it leads into the
/// picture instead of out of it.
pub(super) const ISOMETRIC_SIDE_OFFSET: Vec3 = Vec3::new(-11.0, 13.0, 11.0);
/// How a camera that turns around the player starts: meters away and degrees
/// above. Lower when the player aims with it.
const ORBIT_DISTANCE: f32 = 7.0;
const ORBIT_TILT: f32 = 20.0;
const AIM_TILT: f32 = 6.0;
/// How many world units a 2D camera shows from top to bottom.
pub(super) const FLAT_VIEW: f32 = 14.0;
/// Of the tiles and pictures in pixel art.
const PIXELS_PER_METER: f32 = 16.0;
/// The same for a world to fly through.
const WIDE_VIEW: f32 = 46.0;
/// How low the camera of that goes.
const LOWEST_VIEW: f32 = 14.0;
/// How thick something flat on the ground is in 3D, and how much higher the
/// next one lies.
const PLATE: f32 = 0.04;
const PLATE_STEP: f32 = 0.004;
/// How thick the boards of a ramp are.
const RAMP: f32 = 0.16;

/// How much of a block to build with shows, in 3D.
pub(super) const BRICK: f32 = 0.97;
/// How large a coin and a gem are in 3D.
const COIN: f32 = 1.0;
const GEM: f32 = 0.55;

const BUTTON: f32 = 96.0;
const BUTTON_GAP: f32 = 12.0;
const EDGE: f32 = 28.0;

/// What a block to build with is made of.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Brick {
    Wood,
    Bricks,
    Roof,
    /// Earth with grass on top.
    Turf,
}

impl Brick {
    pub(super) fn prop(self) -> String {
        let what = match self {
            Self::Wood => "body: Wood, top: Planks, thick: 0.1, hang: 0, tufts: 0, moss: 0",
            Self::Bricks => "body: Bricks, color: (0.80, 0.62, 0.50), top: Bare, moss: 0",
            Self::Roof => "body: Bricks, color: (0.62, 0.10, 0.08), top: Bare, moss: 0",
            Self::Turf => "body: Earth, top: Grass, thick: 0.18, tufts: 0.2",
        };
        format!("(kind: Block, size: ({BRICK}, {BRICK}, {BRICK}), {what}, solid: false)")
    }
}

/// How a plan becomes a world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Plan {
    /// Seen from above: the plan's Y is away from the player.
    Ground,
    /// Seen from the side: the plan's Y is up.
    Side,
}

/// What a camera follows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rig {
    /// A player on foot.
    Walker,
    /// A player on foot who aims with the camera, so it looks ahead more
    /// than down.
    Aimer,
    Kart,
    /// A plane that flies.
    Plane,
}

/// How a camera that has every view starts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Start {
    Eyes,
    Behind,
    /// From the player to the camera.
    Offset(Vec3),
}

/// A button on a touch screen. Its name in small letters is the control of actions.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Left,
    Right,
    Up,
    Down,
    Jump,
    /// While a finger turns the view. Otherwise the place it touches counts.
    Shoot,
    Build,
    Take,
    /// Down in the water.
    Dive,
    /// On a horse, and off again.
    Ride,
    Handbrake,
    /// Throttle, and another plane.
    Faster,
    Slower,
    Plane,
}

pub const TWO_WAY: [Button; 2] = [Button::Left, Button::Right];
pub const FOUR_WAY: [Button; 4] = [Button::Left, Button::Right, Button::Up, Button::Down];

impl Button {
    /// Name, icon, corner, and position from that corner in button widths.
    fn layout(self, four_way: bool) -> (&'static str, &'static str, &'static str, (f32, f32)) {
        let right = if four_way { 2.0 } else { 1.0 };
        match self {
            Self::Left => ("Left", "arrow-left", "BottomLeft", (0.0, 0.0)),
            Self::Right => ("Right", "arrow-right", "BottomLeft", (right, 0.0)),
            Self::Down => ("Down", "arrow-down", "BottomLeft", (1.0, 0.0)),
            Self::Up => ("Up", "arrow-up", "BottomLeft", (1.0, 1.0)),
            Self::Jump => ("Jump", "arrow-fat-up", "BottomRight", (0.0, 0.0)),
            Self::Shoot => ("Shoot", "crosshair", "BottomRight", (1.0, 0.0)),
            Self::Build => ("Build", "cube", "BottomRight", (1.0, 0.0)),
            Self::Handbrake => ("Handbrake", "hand-palm", "BottomRight", (0.0, 0.0)),
            Self::Faster => ("Faster", "plus", "BottomRight", (0.0, 1.0)),
            Self::Slower => ("Slower", "minus", "BottomRight", (0.0, 0.0)),
            Self::Plane => ("Plane", "airplane-tilt", "BottomRight", (1.0, 0.0)),
            Self::Dive => ("Dive", "arrow-fat-down", "BottomRight", (1.0, 0.0)),
            Self::Ride => ("Ride", "horse", "BottomRight", (0.0, 1.0)),
            Self::Take => ("Take", "trash", "BottomRight", (0.0, 1.0)),
        }
    }
}

/// A sprite of one color, as a scene file has it.
pub(super) fn sprite(tone: [f32; 3]) -> String {
    format!("(color: {})", color(tone))
}

pub struct Build<'a> {
    pub recipe: &'a Recipe,
    pub scene: Scene,
    plan: Plan,
    files: BTreeMap<String, String>,
    interface: Option<usize>,
    help: Vec<String>,
    /// Degrees to the left that the player and a camera behind them look at
    /// the start: along the level.
    heading: f32,
    /// How many plates lie on the ground. Each lies a little above the one
    /// before, so that a line shows on a road.
    pub(super) plates: u32,
    /// What only decorates. It goes into the scene last and in a group of
    /// its own, so that the level comes first in the list of objects.
    scenery: Vec<Object>,
    /// Uses only what comes with the engine, and so makes no files but the
    /// scene: for a new scene in a project that exists already.
    pub plain: bool,
}

impl<'a> Build<'a> {
    pub fn new(recipe: &'a Recipe) -> Self {
        Self {
            recipe,
            scene: Scene::default(),
            plan: Plan::Ground,
            files: BTreeMap::new(),
            interface: None,
            help: Vec::new(),
            heading: 0.0,
            plates: 0,
            scenery: Vec::new(),
            plain: false,
        }
    }

    /// A build for a scene that brings no files along.
    pub fn plain(recipe: &'a Recipe) -> Self {
        Self {
            plain: true,
            ..Self::new(recipe)
        }
    }

    pub(super) fn is_plain(&self) -> bool {
        self.plain
    }

    pub fn flat(&self) -> bool {
        self.recipe.two_d()
    }

    pub(super) fn plan(&self) -> Plan {
        self.plan
    }

    pub(super) fn heading(&self) -> f32 {
        self.heading
    }

    /// Whether the mouse turns the camera, at least in one of its views.
    pub fn looks_around(&self) -> bool {
        let first = matches!(self.recipe.camera, Some(Camera::FirstPerson | Camera::Both));
        first || self.recipe.angle == Some(Angle::Free)
    }

    // -------------------------------------------------------------------- level

    /// Says how the places of this game are meant, and makes what is around
    /// them: light, and in 3D water for the level to stand in. A world seen
    /// from above also needs `floor`.
    pub fn lay_out(&mut self, plan: Plan) {
        self.plan = plan;
        self.light();
        match (self.flat(), plan) {
            // A scene without files of its own has no pictures.
            (true, Plan::Side) if self.is_plain() => {}
            (true, Plan::Side) => self.backdrop(),
            (true, Plan::Ground) => {}
            (false, _) => {
                self.water();
                // A level seen from the side goes to the right.
                self.heading = if plan == Plan::Side { -90.0 } else { 0.0 };
            }
        }
    }

    /// The same for a world that brings its water in a group of its own, and is seen
    /// from the side only at times.
    pub(super) fn lay_out_dry(&mut self, plan: Plan) {
        self.plan = plan;
        self.light();
        self.heading = if plan == Plan::Side { -90.0 } else { 0.0 };
    }

    /// Puts all that `fill` adds into an object of its own, which may start switched
    /// off.
    pub(super) fn group(
        &mut self,
        name: &str,
        inside: usize,
        on: bool,
        fill: impl FnOnce(&mut Self),
    ) -> usize {
        let mut group = Object::new(name).inside(inside);
        if !on {
            group = group.part(real_scene::OFF, "()");
        }
        let group = self.scene.add(group);
        let others = std::mem::take(&mut self.scenery);
        fill(self);
        self.scene.adopt(group);
        for object in std::mem::replace(&mut self.scenery, others) {
            self.scene.add(object.inside(group));
        }
        group
    }

    /// Where a place of the plan is in the world, on the ground.
    pub fn spot(&self, [x, y]: [f32; 2]) -> Vec3 {
        match (self.flat(), self.plan) {
            (false, Plan::Ground) => Vec3::new(x, 0.0, -y),
            _ => Vec3::new(x, y, 0.0),
        }
    }

    /// The file of a look's material, which the project gets with it.
    fn material(&mut self, look: Look) -> String {
        let name = look.file();
        self.files.insert(name.clone(), look.material());
        name
    }

    /// Adds something that only decorates.
    pub(super) fn decorate(&mut self, object: Object) {
        self.scenery.push(object);
    }

    /// Adds a file to the project.
    pub(super) fn file(&mut self, name: &str, text: String) {
        self.files.insert(name.into(), text);
    }

    /// Makes an object visible in 3D.
    pub(super) fn mesh(&mut self, object: Object, mesh: &str, look: Look) -> Object {
        if self.plain {
            return object.part("MeshRenderer", format!("(mesh: {mesh:?})"));
        }
        let material = self.material(look);
        object.part(
            "MeshRenderer",
            format!("(mesh: {mesh:?}, material: {material:?})"),
        )
    }

    /// What makes an object visible: a mesh in 3D, a sprite in 2D.
    fn skin(&mut self, object: Object, mesh: &str, look: Look) -> Object {
        if self.flat() {
            return object
                .part("Sprite", sprite(look.color()))
                .part("Dimension", "D2");
        }
        self.mesh(object, mesh, look)
    }

    /// The ground of a 3D world seen from above, around the middle of the plan: the
    /// island that belongs to the game. Without files it is a box of this size.
    pub fn floor(&mut self, width: f32, height: f32) {
        if !self.is_plain() {
            self.island();
            return;
        }
        let floor = Object::new("Ground")
            .at(Vec3::new(0.0, -0.5, 0.0))
            .scale(width, 1.0, height);
        let floor = self
            .skin(floor, "cube", Look::Ground)
            .part("Collider", "()");
        self.scene.add(floor);
    }

    /// A box that nothing gets through. `tall` is its height in a 3D world
    /// seen from above.
    pub fn solid(
        &mut self,
        name: &str,
        look: Look,
        at: [f32; 2],
        size: [f32; 2],
        tall: f32,
    ) -> usize {
        if !self.flat() && look == Look::Stone {
            // Walls and platforms are built of the stone of this world.
            let (foot, size) = match self.plan {
                Plan::Side => (
                    self.spot(at) - Vec3::Y * size[1] * 0.5,
                    Vec3::new(size[0], size[1], DEPTH),
                ),
                Plan::Ground => (self.spot(at), Vec3::new(size[0], tall, size[1])),
            };
            return self.stone_block(name, foot, size, true);
        }
        let object = match (self.flat(), self.plan) {
            (true, _) => Object::new(name)
                .at(self.spot(at))
                .scale(size[0], size[1], 1.0),
            (false, Plan::Side) => Object::new(name)
                .at(self.spot(at))
                .scale(size[0], size[1], DEPTH),
            (false, Plan::Ground) => Object::new(name)
                .at(self.spot(at) + Vec3::Y * tall * 0.5)
                .scale(size[0], tall, size[1]),
        };
        let object = self.skin(object, "cube", look).part("Collider", "()");
        self.scene.add(object)
    }

    /// A 2D level of tiles, with a file of its own. `at` is where its first tile begins.
    pub fn level(&mut self, map: &TileMap, at: Vec2) {
        const FILE: &str = "levels/level.tilemap.ron";
        self.file(FILE, map.to_ron());
        let level = Object::new("Level")
            .at(at.extend(0.0))
            .part("Tilemap", format!("(map: {FILE:?})"));
        self.scene.add(level);
    }

    /// Something flat on the ground that nothing bumps into.
    pub fn plate(&mut self, name: &str, look: Look, at: [f32; 2], size: [f32; 2]) -> usize {
        let above = self.plates as f32 * PLATE_STEP;
        self.plates += 1;
        let object = match self.flat() {
            true => Object::new(name)
                .at(self.spot(at) - Vec3::Z * (0.5 - above))
                .scale(size[0], size[1], 1.0),
            false => Object::new(name)
                .at(self.spot(at) + Vec3::Y * (PLATE * 0.5 + above))
                .scale(size[0], PLATE, size[1]),
        };
        let object = self.skin(object, "cube", look);
        self.scene.add(object)
    }

    /// Lets things stand on a plate, and not on the ground below it.
    pub fn harden(&mut self, plate: usize) {
        if !self.flat() {
            self.scene.get(plate).add_part("Collider", "()");
        }
    }

    /// A slope that goes up to the right, from the ground to `high`. 3D only.
    pub fn ramp(&mut self, at: [f32; 2], size: [f32; 2], high: f32) {
        if self.flat() {
            return;
        }
        const BOARDS: usize = 6;
        let long = size[0].hypot(high) / BOARDS as f32;
        let turn = Quat::from_rotation_z((high / size[0]).atan());
        // Its upper side begins at the ground.
        let middle = Vec3::Y * high * 0.5 - turn * Vec3::Y * RAMP * 0.5;
        for board in 0..BOARDS {
            let along = (board as f32 + 0.5 - BOARDS as f32 * 0.5) * long;
            let object = Object::new("Ramp")
                .at(self.spot(at) + middle + turn * Vec3::X * along)
                .rotation(turn)
                .scale(long, RAMP, size[1])
                .part("Collider", "()");
            let look = [Look::Crate, Look::Band][board % 2];
            let object = self.skin(object, "cube", look);
            self.scene.add(object);
        }
    }

    /// A square mark on the ground, where something belongs.
    pub fn mark(&mut self, name: &str, look: Look, at: [f32; 2], size: f32) -> usize {
        if self.flat() {
            let mark = Object::new(name)
                .at(self.spot(at) - Vec3::Z * 0.5)
                .pictured("mark", size / 0.8);
            return self.scene.add(mark);
        }
        // A ring that glows around a smaller square.
        const PART: f32 = 0.42;
        let mark = self.plate(name, look, at, [size * PART, size * PART]);
        {
            let ring = Object::new("Ring")
                .at(self.spot(at) + Vec3::Y * 0.02)
                .rotation(Quat::from_rotation_x(FRAC_PI_2))
                .scale(size, size, size * 0.6);
            let ring = self.mesh(ring, "ring", look);
            self.decorate(ring);
        }
        mark
    }

    /// Shows a crate for an object with the size of the crate. What is hit is the
    /// object itself.
    pub fn crate_model(&mut self, parent: usize) {
        let model = Object::new("Model")
            .at(Vec3::NEG_Y * 0.5)
            .part("Prop", "(kind: Crate, solid: false)");
        self.scene.add(model.inside(parent));
    }

    /// A wooden box, `tall` in a 3D world seen from above.
    pub fn crate_box(&mut self, name: &str, at: [f32; 2], size: [f32; 2], tall: f32) -> usize {
        if self.flat() {
            let crate_box = Object::new(name)
                .at(self.spot(at) + Vec3::Z * FIGURES)
                .part("Dimension", "D2")
                .part("Collider", box_of(size, Vec2::ZERO));
            let crate_box = self.scene.add(crate_box);
            let (picture, wide) = match size[0] > 1.0 {
                true => ("wide_crate", 2.0),
                false => ("crate", 0.92),
            };
            self.show(crate_box, picture, size[0] / wide, size[1] * 0.4);
            return crate_box;
        }
        let crate_box = Object::new(name)
            .at(self.spot(at) + Vec3::Y * tall * 0.5)
            .scale(size[0], tall, size[1])
            .part("Collider", "()");
        let crate_box = self.scene.add(crate_box);
        self.crate_model(crate_box);
        crate_box
    }

    /// Something to shoot at: a ball with a white band on a post in 3D, and
    /// rings in 2D. What is hit is its box of `size`, `tall` in 3D.
    pub fn target(&mut self, at: [f32; 2], size: [f32; 2], tall: f32) -> usize {
        if self.flat() {
            // It stands on the lower side of its box.
            let foot = size[1] * 0.5;
            let target = Object::new("Target")
                .at(self.spot(at) + Vec3::Z * (FIGURES - 0.1))
                .part("Dimension", "D2")
                .part("Collider", box_of(size, Vec2::ZERO));
            let target = self.scene.add(target);
            self.show(target, "target", size[1] / 1.1, foot);
            return target;
        }
        let shape = format!("(shape: Box(size: ({}, {tall}, {})))", size[0], size[1]);
        let target = Object::new("Target")
            .at(self.spot(at) + Vec3::Y * tall * 0.5)
            .part("Collider", shape);
        let target = self.scene.add(target);
        // A round board on a stand that looks at the middle of the arena.
        let round = size[0].min(size[1]);
        let to_middle = Quat::from_rotation_y(at[0].atan2(-at[1]));
        let middle = tall * 0.5 - round * 0.5;
        let board = Object::new("Board")
            .at(Vec3::Y * middle)
            .rotation(to_middle);
        let board = self.scene.add(board.inside(target));
        // Every ring lies a little in front of the larger one.
        for (ring, (look, part)) in [
            (Look::Band, 1.0),
            (Look::White, 0.92),
            (Look::Target, 0.70),
            (Look::White, 0.46),
            (Look::Target, 0.22),
        ]
        .into_iter()
        .enumerate()
        {
            let thick = 0.12 + ring as f32 * 0.024;
            let ring = Object::new("Ring")
                .rotation(Quat::from_rotation_x(FRAC_PI_2))
                .scale(round * part, thick, round * part);
            let ring = self.mesh(ring, "cylinder", look);
            self.scene.add(ring.inside(board));
        }
        // Two legs in front that lean, and one behind.
        for (side, back) in [(-0.34, -0.1), (0.34, -0.1), (0.0, 0.42)] {
            let foot = Vec3::new(side * round, -tall * 0.5 - middle, back * round);
            let top = Vec3::new(side * round * 0.4, round * 0.42, 0.1);
            let leg = Object::new("Leg")
                .at((foot + top) * 0.5)
                .rotation(Quat::from_rotation_arc(Vec3::Y, (top - foot).normalize()))
                .scale(0.07, foot.distance(top), 0.07);
            let leg = self.mesh(leg, "cube", Look::Crate);
            self.scene.add(leg.inside(board));
        }
        target
    }

    /// A coin, gem or the like that the player collects by touching it.
    pub fn pickup(&mut self, name: &str, look: Look, at: [f32; 2]) {
        if self.flat() {
            let picture = match look {
                Look::Gold => "coin",
                _ => "gem",
            };
            let wide = ITEM_SIZE * 1.2;
            let shape = format!("(shape: Box(size: ({wide}, {wide}, 1.0)), sensor: true)");
            let item = Object::new(name)
                .at(self.spot(at) + Vec3::Z * (FIGURES - 0.1))
                .pictured(picture, 1.0)
                .part("Dimension", "D2")
                .part("Collider", shape)
                // Its pictures turn it.
                .script("pickup", &[("turn_speed", 0.0.into())]);
            self.scene.add(item);
            return;
        }
        let lift = match self.plan {
            Plan::Ground => Vec3::Y * ITEM_HEIGHT,
            Plan::Side => Vec3::ZERO,
        };
        let shape =
            format!("(shape: Box(size: ({ITEM_SIZE}, {ITEM_SIZE}, {ITEM_SIZE})), sensor: true)");
        let item = Object::new(name)
            .at(self.spot(at) + lift)
            .part("Collider", shape)
            .script("pickup", &[]);
        let item = self.scene.add(item);
        // What turns is inside, so that it turns around its middle whatever
        // its shape is.
        let shape = match look {
            // A coin that stands on its rim.
            Look::Gold => Object::new("Gold")
                .at(Vec3::NEG_Y * COIN * 0.45)
                .scale(COIN, COIN, COIN)
                .part("Prop", "(kind: Coin)"),
            // A cube that stands on a corner.
            _ => {
                let corner_up =
                    Quat::from_rotation_x(CORNER_UP) * Quat::from_rotation_z(FRAC_PI_2 * 0.5);
                let stone = Object::new("Stone")
                    .rotation(corner_up)
                    .scale(GEM, GEM, GEM);
                self.mesh(stone, "cube", look)
            }
        };
        self.scene.add(shape.inside(item));
        // A little light of its own color on the ground around it.
        let [red, green, blue] = look.color();
        let glow = Object::new("Glow")
            .part(
                "PointLight",
                format!("(color: ({red}, {green}, {blue}), intensity: 6, range: 3.5)"),
            )
            .inside(item);
        self.scene.add(glow);
    }

    /// A file with something that scripts can add to the game.
    pub fn prefab(&mut self, file: &str, prefab: Scene) {
        self.take_scripts(&prefab);
        self.files.insert(
            format!("prefabs/{file}.prefab.ron"),
            prefab.text(self.recipe.language),
        );
    }

    /// A small ball that flies, for `shoot.lua`.
    pub fn bullet_prefab(&mut self) {
        let bullet = Object::new("Bullet");
        let bullet = match self.flat() {
            true => bullet.pictured("ball", 1.0).part("Dimension", "D2"),
            false => {
                let bullet = bullet.scale(0.25, 0.25, 0.25);
                self.mesh(bullet, "sphere", Look::Accent)
            }
        };
        let radius = if self.flat() { 0.13 } else { 0.5 };
        let bullet = bullet
            .part(
                "Collider",
                format!("(shape: Sphere(radius: {radius}), sensor: true)"),
            )
            .part("RigidBody", "(gravity_scale: 0.0, additional_mass: 0.1)")
            .script("bullet", &[]);
        let mut prefab = Scene::default();
        prefab.add(bullet);
        self.prefab("bullet", prefab);
    }

    /// A block of one meter, for `blocks.lua`. It looks like the blocks that
    /// `solid` makes.
    pub fn block_prefab(&mut self) {
        let level = std::mem::take(&mut self.scene);
        self.block([0.0, 0.0], 0.0);
        let mut prefab = std::mem::replace(&mut self.scene, level);
        // Scripts say where a new block goes.
        prefab.get(0).move_to(Vec3::ZERO);
        self.prefab("block", prefab);
    }

    /// A block of one meter to build with. In 3D what shows is a little
    /// smaller than what is solid, so that blocks in a row stay single blocks.
    /// `level` is how many blocks lie below it in a 3D world seen from above.
    pub fn block(&mut self, at: [f32; 2], level: f32) -> usize {
        if self.flat() {
            let block = Object::new("Block")
                .at(self.spot(at))
                .part("Dimension", "D2")
                .part("Collider", box_of([1.0; 2], Vec2::ZERO));
            if self.plan == Plan::Side {
                return self.scene.add(block.pictured("brick", 1.0));
            }
            let block = self.scene.add(block);
            let shown = self.show(block, "block_above", 1.0, 0.0);
            // As figures are, so that one can stand behind it.
            let place = self.scene.get(shown).place();
            self.scene.get(shown).move_to(place.with_z(FIGURES));
            return block;
        }
        self.block_of(Brick::Wood, at, level)
    }

    /// The same made of something else. 3D only.
    pub fn block_of(&mut self, brick: Brick, at: [f32; 2], level: f32) -> usize {
        let lift = match self.plan {
            Plan::Ground => Vec3::Y * (0.5 + level),
            Plan::Side => Vec3::ZERO,
        };
        let block = Object::new("Block")
            .at(self.spot(at) + lift)
            .part("Collider", "()");
        let block = self.scene.add(block);
        let shown = Object::new("Brick")
            .at(Vec3::NEG_Y * BRICK * 0.5)
            .part("Prop", brick.prop())
            // Keeps its edges hard instead of melting into its neighbors.
            .part("EdgeBlend", "(amount: 0)");
        self.scene.add(shown.inside(block));
        block
    }

    // ------------------------------------------------------------------- player

    /// Someone who walks: with jumps where there is gravity.
    pub fn player(&mut self, at: [f32; 2]) -> usize {
        let player = match (self.flat(), self.plan) {
            (false, _) => return self.player_3d(at),
            (true, Plan::Side) => {
                // `at` is where the feet are.
                Object::new("Player")
                    .at(self.spot(at) + Vec3::new(0.0, 0.6, FIGURES))
                    .part("Dimension", "D2")
                    .part("Collider", box_of([0.7, 1.1], Vec2::ZERO))
                    .part("CharacterController", "()")
                    .part("Footsteps", "()")
                    .script("run", &[])
            }
            (true, Plan::Ground) => Object::new("Player")
                .at(self.spot(at) + Vec3::Z * FIGURES)
                .part("Dimension", "D2")
                .part("Collider", "(shape: Sphere(radius: 0.38))")
                .part(
                    "RigidBody",
                    "(gravity_scale: 0.0, lock_rotation: (false, false, true))",
                )
                .script("walk_2d", &[]),
        };
        let player = self.scene.add(player);
        self.flat_figure(player);
        player
    }

    fn player_3d(&mut self, at: [f32; 2]) -> usize {
        let camera = self.recipe.camera;
        let side_only =
            camera == Some(Camera::ThirdPerson) && self.recipe.angle == Some(Angle::Side);
        let player = Object::new("Player")
            .at(self.spot(at) + Vec3::Y * PLAYER_HEIGHT)
            .part("Collider", "(shape: Capsule(radius: 0.5, height: 2.0))")
            .part("CharacterController", "()")
            // In water that is deep enough, and up what has a Climbable.
            .part("Swimming", "()")
            .part("Climbing", "()")
            // Grass bends away from the player.
            .part("Presence", "(radius: 0.9)")
            // Prints and dust, by what the ground is made of.
            .part("Footsteps", "()")
            .script("walk", &[("side_only", side_only.into())]);
        let player = self.scene.add(player);
        self.figure(player, 1.0, true);
        player
    }

    /// Someone who goes from square to square and is `size` wide, for
    /// `step.lua`.
    pub fn stepper(&mut self, at: [f32; 2], size: f32, tall: f32) -> usize {
        if self.flat() {
            let player = Object::new("Player")
                .at(self.spot(at) + Vec3::Z * FIGURES)
                .part("Dimension", "D2")
                .part("Collider", box_of([size; 2], Vec2::ZERO));
            let player = self.scene.add(player);
            self.flat_figure(player);
            return player;
        }
        let shape = format!("(shape: Box(size: ({size}, {tall}, {size})))");
        let player = Object::new("Player")
            .at(self.spot(at) + Vec3::Y * tall * 0.5)
            .part("Collider", shape);
        let player = self.scene.add(player);
        // The figure is two meters tall.
        self.figure(player, tall * 0.5, false);
        player
    }

    /// Adds a script to an object that is in the scene already.
    pub fn add_script(
        &mut self,
        object: usize,
        name: &'static str,
        values: &[(&'static str, Value)],
    ) {
        self.scene.get(object).add_script(name, values);
    }

    /// What the player drives. `garage` lets them choose another one.
    pub fn car(&mut self, at: [f32; 2]) -> usize {
        let flat = self.flat();
        let car = Object::new("Player");
        let car = if flat {
            let [x, y] = [CAR_SIZE.x, CAR_SIZE.z].map(|side| side * CAR_SCALE_2D);
            car.at(self.spot(at) + Vec3::Z * 0.5)
                .part("Dimension", "D2")
                .part(
                    "Collider",
                    format!("(shape: Box(size: ({x}, {y}, 1.0)), friction: 0.2)"),
                )
                .part("RigidBody", "(gravity_scale: 0.0)")
                .part("CarPhysics", "()")
                .part("TireMarks", "(width: 0.12)")
                .script("kart", &[("two_d", true.into())])
        } else {
            let Vec3 { x, y, z } = CAR_SIZE;
            car.at(self.spot(at) + Vec3::Y * CAR_MIDDLE)
                .part(
                    "Collider",
                    format!("(shape: Box(size: ({x}, {y}, {z})), friction: 0.2)"),
                )
                .part("RigidBody", "()")
                .part("CarPhysics", "()")
                .part("TireMarks", "()")
                .part("Presence", "(radius: 1.6)")
                .script("kart", &[])
        };
        let car = self.scene.add(car);
        self.car_parts(car);
        car
    }

    // ------------------------------------------------------------------- camera

    fn camera_object(&self, place: Vec3) -> Object {
        if self.flat() {
            let view = if self.wide() { WIDE_VIEW } else { FLAT_VIEW };
            let camera = format!(
                "(projection: Orthographic(height: {view}), sky: false, clear: Some({}), pixels_per_meter: {PIXELS_PER_METER})",
                color(self.sky_2d())
            );
            let up = match self.wide() {
                true => place.y.max(LOWEST_VIEW),
                false => place.y,
            };
            return Object::new("Camera")
                .at(Vec3::new(place.x, up, 0.0))
                .part("Camera", camera)
                .part("AudioListener", "(ignore_z: true, pan_strength: 0.8)");
        }
        Object::new("Camera")
            .at(place)
            .part("Camera", "()")
            .part("AudioListener", "(ignore_z: false, pan_strength: 0.8)")
    }

    /// A camera that stands still and looks at a place of the plan. `back` and
    /// `up` say from where, in 3D.
    pub fn still_camera(&mut self, at: [f32; 2], back: f32, up: f32) {
        let target = self.spot(at);
        let camera = match self.flat() {
            true => self.camera_object(target),
            false => self
                .camera_object(target + Vec3::new(0.0, up, back))
                .looking_at(target),
        };
        self.scene.add(camera);
    }

    /// The camera that was chosen, following the object at `target`.
    pub fn camera(&mut self, rig: Rig, target: usize) {
        let player = self.scene.get(target).place();
        if self.flat() {
            let values: &[(&'static str, Value)] = match rig {
                Rig::Plane => &[
                    ("softness", Value::Number(0.4)),
                    ("ahead", Value::Number(0.7)),
                    // Shows the airport rather than the sea in front of it.
                    ("lowest", Value::Number(LOWEST_VIEW)),
                ],
                _ => &[],
            };
            let camera = self.camera_object(player).script("camera_2d", values);
            self.scene.add(camera);
            return;
        }
        let camera = match self.recipe.camera {
            Some(Camera::FirstPerson) => self.first_person(rig, player).script(true),
            Some(Camera::ThirdPerson) | None => {
                let angle = self.recipe.angle;
                self.third_person(rig, player, angle).script(true)
            }
            Some(Camera::Both) => {
                let (first, third) = (
                    self.first_person(rig, player),
                    self.third_person(rig, player, self.recipe.angle),
                );
                self.help("Change view", "V");
                let switch = match self.recipe.language {
                    // It finds them by their class.
                    Language::CSharp => Vec::new(),
                    _ => vec![("first", first.name.into()), ("second", third.name.into())],
                };
                // It stands where the one that is on puts it.
                let (on, off) = match self.recipe.first_camera() {
                    Some(Camera::FirstPerson) => (first, third),
                    _ => (third, first),
                };
                let (name, values) = off.settings(false);
                on.script(true)
                    .script(name, &values)
                    .script("switch_view", &switch)
            }
        };
        self.scene.add(camera);
    }

    /// A camera with all the ways to look at a walker. It starts in their head, behind
    /// them, or `offset` away. `behind` is the color behind the world while it is `flat`.
    pub(super) fn every_camera(
        &mut self,
        target: usize,
        start: Start,
        flat: bool,
        behind: [f32; 3],
    ) {
        let player = self.scene.get(target).place();
        let first = self.first_person(Rig::Walker, player);
        let orbit = self.third_person(Rig::Walker, player, Some(Angle::Free));
        let offset = match start {
            Start::Offset(offset) => offset,
            _ => SIDE_OFFSET,
        };
        let follow = View {
            name: "follow",
            values: vec![("offset", offset.into()), ("softness", 0.12.into())],
            object: self.camera_object(player + offset).looking_at(player),
        };
        let (on, off) = match start {
            Start::Eyes => (first, [orbit, follow]),
            Start::Behind => (orbit, [first, follow]),
            Start::Offset(_) => (follow, [first, orbit]),
        };
        let mut camera = on.script(true);
        for view in off {
            let (name, values) = view.settings(false);
            camera = camera.script(name, &values);
        }
        let clear = color(behind);
        let settings = match flat {
            true => format!(
                "(projection: Orthographic(height: {FLAT_VIEW}), sky: false, clear: Some({clear}), pixels_per_meter: {PIXELS_PER_METER})"
            ),
            false => format!("(clear: Some({clear}))"),
        };
        camera.set_part("Camera", settings);
        self.scene.add(camera);
    }

    fn first_person(&mut self, rig: Rig, player: Vec3) -> View {
        match rig {
            Rig::Walker | Rig::Aimer => {
                self.help("Look", "Mouse (click to catch it, Escape lets go)");
                let eye = player + Vec3::Y * 0.7;
                let ahead = Quat::from_rotation_y(self.heading.to_radians()) * Vec3::NEG_Z;
                View {
                    name: "first_person",
                    values: vec![("turn", self.heading.into())],
                    object: self.camera_object(eye).looking_at(eye + ahead),
                }
            }
            Rig::Plane => {
                // Where `cockpit.lua` starts.
                let eyes = player + Vec3::new(0.0, 1.98, -1.2);
                View {
                    name: "cockpit",
                    values: Vec::new(),
                    object: self
                        .camera_object(eyes)
                        .looking_at(eyes - Vec3::new(0.0, 0.07, 1.0)),
                }
            }
            Rig::Kart => {
                // Where `seat.lua` starts.
                let seat = player + Vec3::new(0.0, 0.77, 0.25);
                View {
                    name: "seat",
                    values: Vec::new(),
                    object: self
                        .camera_object(seat)
                        .looking_at(seat - Vec3::new(0.0, 0.25, 1.0)),
                }
            }
        }
    }

    fn third_person(&mut self, rig: Rig, player: Vec3, angle: Option<Angle>) -> View {
        let offset = match angle {
            Some(Angle::Side) => SIDE_OFFSET,
            Some(Angle::TopDown) => TOP_OFFSET,
            Some(Angle::Isometric) if self.plan == Plan::Side => ISOMETRIC_SIDE_OFFSET,
            Some(Angle::Isometric) => ISOMETRIC_OFFSET,
            Some(Angle::Free) | None => {
                return match rig {
                    Rig::Walker | Rig::Aimer => {
                        self.help("Look", "Mouse (click to catch it, Escape lets go)");
                        let degrees = if rig == Rig::Aimer {
                            AIM_TILT
                        } else {
                            ORBIT_TILT
                        };
                        // Where `orbit.lua` starts.
                        let (turn, tilt) = (self.heading.to_radians(), degrees.to_radians());
                        let middle = player + Vec3::Y;
                        let away =
                            Vec3::new(turn.sin() * tilt.cos(), tilt.sin(), turn.cos() * tilt.cos());
                        let away = away * ORBIT_DISTANCE;
                        View {
                            name: "orbit",
                            values: vec![("turn", self.heading.into()), ("tilt", degrees.into())],
                            object: self.camera_object(middle + away).looking_at(middle),
                        }
                    }
                    Rig::Plane => View {
                        name: "fly_camera",
                        values: Vec::new(),
                        object: self
                            .camera_object(player + Vec3::new(0.0, 5.5, 14.0))
                            .looking_at(player + Vec3::new(0.0, 1.5, -14.0)),
                    },
                    Rig::Kart => View {
                        name: "chase",
                        values: Vec::new(),
                        object: self
                            .camera_object(player + Vec3::new(0.0, 3.5, 8.0))
                            .looking_at(player + Vec3::Y),
                    },
                };
            }
        };
        View {
            name: "follow",
            values: vec![("offset", offset.into())],
            object: self.camera_object(player + offset).looking_at(player),
        }
    }

    // ---------------------------------------------------------------- interface

    pub(super) fn interface(&mut self) -> usize {
        if let Some(interface) = self.interface {
            return interface;
        }
        let interface = Object::interface("Interface", "(fill: (1, 1))");
        let interface = self.scene.add(interface);
        self.interface = Some(interface);
        interface
    }

    /// One line of the list of controls in the corner.
    pub fn help(&mut self, action: &str, keys: &str) {
        let line = format!("{action}: {keys}");
        if !self.help.contains(&line) {
            self.help.push(line);
        }
    }

    /// A text in the top right corner, with a script that keeps it up to date.
    pub fn status(
        &mut self,
        name: &str,
        text: &str,
        script: Option<(&'static str, &[(&'static str, Value)])>,
    ) {
        self.status_at(
            "(anchor: TopRight, position: (-28, 20))",
            name,
            text,
            script,
        );
    }

    /// The same where `place` says, which is the settings of a `UiElement`.
    pub fn status_at(
        &mut self,
        place: &str,
        name: &str,
        text: &str,
        script: Option<(&'static str, &[(&'static str, Value)])>,
    ) {
        let interface = self.interface();
        let mut status = Object::interface(name, place)
            .part(
                "UiText",
                format!("(text: {text:?}, size: 30, color: (1, 0.72, 0.15, 1), outline: 2)"),
            )
            .inside(interface);
        if let Some((script, values)) = script {
            // A tap on it starts again, see the script.
            status = status
                .part("UiButton", "(keyboard: false)")
                .script(script, values);
        }
        self.scene.add(status);
    }

    /// A box at the bottom for what signs say. Hidden until a script shows it.
    pub fn message(&mut self) {
        let interface = self.interface();
        let message = Object::interface(
            "Message",
            "(anchor: Bottom, position: (0, -150), padding: (28, 18), visible: false)",
        )
        .part("UiPanel", "(color: (0.02, 0.03, 0.05, 0.85), corner: 14)")
        .part("UiText", "(text: \"\", size: 28)")
        .inside(interface);
        self.scene.add(message);
    }

    /// A mark in the middle of the screen, if the mouse can turn the camera.
    pub fn crosshair(&mut self) {
        if !self.looks_around() {
            return;
        }
        let interface = self.interface();
        let crosshair = Object::interface("Crosshair", "(anchor: Center)")
            .part("UiIcon", "(name: \"plus\", size: 26, outline: 2)")
            .script("crosshair", &[])
            .inside(interface);
        self.scene.add(crosshair);
    }

    /// Buttons for fingers, if the game is also for phones.
    pub fn touch(&mut self, buttons: &[Button]) {
        if !self.recipe.has(Platform::Mobile) {
            return;
        }
        let interface = self.interface();
        // Next to a keyboard they would only be in the way.
        let has_keys = self.recipe.has(Platform::Desktop);
        let touch = Object::interface("Touch", "(fill: (1, 1))")
            .script("touch", &[("only_on_phones", has_keys.into())])
            .inside(interface);
        let touch = self.scene.add(touch);
        let four_way = buttons.contains(&Button::Up);
        let mut layouts: Vec<_> = buttons.iter().map(|b| b.layout(four_way)).collect();
        // A hybrid has its own buttons for that.
        if self.recipe.camera == Some(Camera::Both) && self.recipe.game != Game::Hybrid {
            // The first free place from the corner on.
            let free = [(0.0, 0.0), (0.0, 1.0), (1.0, 1.0)]
                .into_iter()
                .find(|place| {
                    !layouts
                        .iter()
                        .any(|b| b.2 == "BottomRight" && b.3 == *place)
                });
            layouts.push(("View", "eye", "BottomRight", free.unwrap_or((2.0, 0.0))));
        }
        for (name, icon, corner, (right, up)) in layouts {
            let step = BUTTON + BUTTON_GAP;
            let side = if corner == "BottomLeft" { 1.0 } else { -1.0 };
            let (x, y) = (side * (EDGE + right * step), -(EDGE + up * step));
            let element =
                format!("(anchor: {corner}, position: ({x}, {y}), size: ({BUTTON}, {BUTTON}))");
            let mut button = Object::interface(name, &element)
                .part("UiPanel", "(color: (0.02, 0.03, 0.05, 0.45), corner: 48)")
                .part(
                    "UiIcon",
                    format!("(name: {icon:?}, filled: true, size: 44)"),
                )
                .part("UiButton", "(keyboard: false)")
                .part(
                    "TouchControl",
                    format!("(control: {:?})", name.to_lowercase()),
                )
                .inside(touch);
            if matches!(name, "Shoot" | "Build") {
                // Only there while a finger turns the view.
                button = button.script("crosshair", &[]);
            }
            self.scene.add(button);
        }
    }

    // -------------------------------------------------------------------- files

    /// The file of a script, for texts that tell where to look.
    pub fn script_file(&self, name: &str) -> String {
        files::script_file(name, self.recipe.language)
    }

    fn take_scripts(&mut self, scene: &Scene) {
        let language = self.recipe.language;
        let mut wanted: Vec<_> = scene.scripts().collect();
        while let Some(name) = wanted.pop() {
            let file = self.script_file(name);
            if self.files.contains_key(&file) {
                continue;
            }
            let text = files::script(name, language);
            wanted.extend(files::required(text, language));
            let text = match language {
                Language::Nodes => crate::nodes::in_order(text, &crate::nodes::usual_catalogue()),
                _ => text.into(),
            };
            self.files.insert(file, text);
        }
    }

    /// All files of the project except its settings, by name.
    pub fn finish(self) -> BTreeMap<String, String> {
        self.finish_as(SCENE)
    }

    /// The same as one prefab, with all objects inside of one. For pictures of it.
    pub fn into_prefab(mut self, name: &str) -> BTreeMap<String, String> {
        self.place_scenery();
        self.scene.gather();
        self.finish_as(name)
    }

    fn place_scenery(&mut self) {
        if !self.scenery.is_empty() {
            let group = self.scene.add(Object::new("Scenery"));
            for object in std::mem::take(&mut self.scenery) {
                self.scene.add(object.inside(group));
            }
        }
    }

    fn finish_as(mut self, file: &str) -> BTreeMap<String, String> {
        if !self.help.is_empty() {
            let interface = self.interface();
            let text = self.help.join("\n");
            // Letters over a world of letters need something dark behind them, and the
            // buttons of this game need the top of narrow windows.
            let hybrid = self.recipe.game == Game::Hybrid;
            let place = match hybrid {
                true => "(anchor: BottomLeft, position: (16, -16), padding: (14, 10))",
                false => "(anchor: TopLeft, position: (28, 20))",
            };
            let mut help = Object::interface("Help", place)
                .part(
                    "UiText",
                    format!("(text: {text:?}, size: 20, align: TopLeft, outline: 2)"),
                )
                .inside(interface);
            if hybrid {
                help = help.part("UiPanel", "(color: (0.02, 0.03, 0.05, 0.5), corner: 16)");
            }
            self.scene.add(help);
        }
        self.place_scenery();
        let scene = std::mem::take(&mut self.scene);
        self.take_scripts(&scene);
        let text = scene.text(self.recipe.language);
        self.files.insert(file.into(), text);
        if let Some(text) = super::input::file(&self.files) {
            self.files.insert(super::input::FILE.into(), text);
        }
        self.files
    }
}

/// One way a camera looks at the game: a script, its settings, and the camera
/// where that script would put it first.
struct View {
    name: &'static str,
    values: Vec<(&'static str, Value)>,
    object: Object,
}

impl View {
    fn settings(&self, active: bool) -> (&'static str, Vec<(&'static str, Value)>) {
        let mut values = self.values.clone();
        // On is what scripts start with, so only off is written.
        if !active {
            values.push(("active", false.into()));
        }
        (self.name, values)
    }

    fn script(self, active: bool) -> Object {
        let (name, values) = self.settings(active);
        self.object.script(name, &values)
    }
}

impl Build<'_> {
    /// A creature that sleeps until the player is close, and then finds its way
    /// to them around every wall.
    pub fn slime(&mut self, at: [f32; 2]) {
        let slime = Object::new("Slime").script("slime", &[]);
        if self.flat() {
            let slime = slime
                .at(self.spot(at) + Vec3::Z * 0.4)
                .part("Dimension", "D2")
                .part("Collider", "(shape: Sphere(radius: 0.4))")
                .part(
                    "RigidBody",
                    "(gravity_scale: 0.0, lock_rotation: (false, false, true))",
                )
                .part(
                    "NavAgent",
                    "(speed: 4.2, turning: 0, radius: 0.45, stop_distance: 0.6)",
                );
            let slime = self.scene.add(slime);
            self.show(slime, "slime", 0.85, 0.32);
            return;
        }
        let slime = slime
            .at(self.spot(at) + Vec3::Y * 0.5)
            .part("Collider", "(shape: Sphere(radius: 0.5))")
            .part("CharacterController", "()")
            .part("Presence", "(radius: 0.8)")
            .part(
                "NavAgent",
                "(speed: 4.2, radius: 0.5, height: 1.0, stop_distance: 0.6)",
            );
        let slime = self.scene.add(slime);
        let body = Object::new("Body").at(Vec3::NEG_Y * 0.08);
        let body = self.scene.add(body.inside(slime));
        for (name, look, at, size) in [
            ("Blob", Look::Slime, [0.0, 0.0, 0.0], [1.16, 0.84, 1.1]),
            ("Eye", Look::White, [-0.2, 0.14, -0.43], [0.24, 0.3, 0.16]),
            ("Eye", Look::White, [0.2, 0.14, -0.43], [0.24, 0.3, 0.16]),
            (
                "Pupil",
                Look::Dark,
                [-0.18, 0.14, -0.49],
                [0.11, 0.16, 0.08],
            ),
            ("Pupil", Look::Dark, [0.18, 0.14, -0.49], [0.11, 0.16, 0.08]),
        ] {
            let part = Object::new(name)
                .at(at.into())
                .scale(size[0], size[1], size[2]);
            let part = self.mesh(part, "sphere", look);
            self.scene.add(part.inside(body));
        }
    }

    /// A board that shows `text` while the player stands close to it.
    pub fn sign(&mut self, at: [f32; 2], text: &str) {
        let lift = if self.flat() {
            Vec3::Z * FIGURES
        } else {
            Vec3::Y * 0.7
        };
        let sign = Object::new("Sign")
            .at(self.spot(at) + lift)
            .part("Collider", "(shape: Sphere(radius: 2.2), sensor: true)")
            .script("sign", &[("text", text.into())]);
        let sign = match self.flat() {
            true => sign.part("Dimension", "D2"),
            false => sign,
        };
        let sign = self.scene.add(sign);
        if self.flat() {
            self.show(sign, "sign", 0.85, 0.3);
            return;
        }
        // Around the middle of the sign, whose foot is `lift` below.
        for (name, look, at, size) in [
            ("Post", Look::Band, [0.0, -0.15, -0.08], [0.14, 1.1, 0.14]),
            ("Frame", Look::Band, [0.0, 0.5, 0.0], [1.3, 0.8, 0.1]),
            ("Board", Look::Crate, [0.0, 0.5, 0.02], [1.14, 0.64, 0.12]),
            ("Line", Look::Band, [-0.04, 0.62, 0.03], [0.86, 0.07, 0.12]),
            ("Line", Look::Band, [0.0, 0.48, 0.03], [0.94, 0.07, 0.12]),
            ("Line", Look::Band, [-0.14, 0.34, 0.03], [0.66, 0.07, 0.12]),
        ] {
            let part = Object::new(name)
                .at(at.into())
                .scale(size[0], size[1], size[2]);
            let part = self.mesh(part, "cube", look);
            self.scene.add(part.inside(sign));
        }
    }
}

/// How far a cube is tilted so that it stands on a corner: the angle between
/// its diagonal and an edge.
const CORNER_UP: f32 = 0.9553;
