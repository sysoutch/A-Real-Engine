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
use super::looks::{flat, Look};
use super::options::{Angle, Camera, Language, Platform, Recipe};
use super::scene::{color, Object, Scene, Value};
use super::scenery::MARGIN;

const SCENE: &str = "scenes/main.scene.ron";
/// How far things reach towards the camera in a 3D world laid out from the
/// side.
const DEPTH: f32 = 4.0;
/// Height of the middle of a standing player above the ground.
const PLAYER_HEIGHT: f32 = 1.02;
const ITEM_HEIGHT: f32 = 1.0;
const ITEM_SIZE: f32 = 0.5;
/// From the player to a camera with a fixed angle.
const SIDE_OFFSET: Vec3 = Vec3::new(0.0, 2.5, 13.0);
const TOP_OFFSET: Vec3 = Vec3::new(0.0, 18.0, 3.0);
const ISOMETRIC_OFFSET: Vec3 = Vec3::new(11.0, 13.0, 11.0);
/// The same for a level that goes to the right, so that it leads into the
/// picture instead of out of it.
const ISOMETRIC_SIDE_OFFSET: Vec3 = Vec3::new(-11.0, 13.0, 11.0);
/// How a camera that turns around the player starts: meters away and degrees
/// above. Lower when the player aims with it.
const ORBIT_DISTANCE: f32 = 7.0;
const ORBIT_TILT: f32 = 20.0;
const AIM_TILT: f32 = 6.0;
/// How many world units a 2D camera shows from top to bottom.
const FLAT_VIEW: f32 = 14.0;
/// The same for a world to fly through.
const WIDE_VIEW: f32 = 46.0;
/// How thick the shaded edge of a 2D block is: the lighter top of one seen
/// from the side, and the darker front of one seen from above.
const EDGE_2D: f32 = 0.16;
const GRASS_2D: f32 = 0.28;
/// How far the earth below a 2D ground goes down: out of the picture.
const EARTH_2D: f32 = 14.0;
const WIDE_EARTH_2D: f32 = 60.0;
/// How wide grass and bushes grow at the far edge of ground seen from the
/// side in 3D, where the player does not walk.
const VERGE: f32 = 1.2;

/// How thick something flat on the ground is in 3D, and how much higher the
/// next one lies.
const PLATE: f32 = 0.04;
const PLATE_STEP: f32 = 0.004;
/// How thick the boards of a ramp are.
const RAMP: f32 = 0.16;

/// How much of a block to build with shows, in 3D.
const BRICK: f32 = 0.94;
/// The same in 2D, where the rest is a darker rim.
const BRICK_2D: f32 = 0.84;
/// How wide a coin and a gem are in 3D.
const COIN: f32 = 0.75;
const GEM: f32 = 0.55;

const BUTTON: f32 = 96.0;
const BUTTON_GAP: f32 = 12.0;
const EDGE: f32 = 28.0;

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

/// A button on a touch screen. Its name is what `controls.lua` asks for.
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
            (true, Plan::Side) => self.backdrop(),
            (true, Plan::Ground) => {}
            (false, _) => {
                self.water();
                // A level seen from the side goes to the right.
                self.heading = if plan == Plan::Side { -90.0 } else { 0.0 };
            }
        }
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

    /// A sprite on top of the sprite of `parent`. Place and size are parts of
    /// the parent's size.
    fn layer(&mut self, parent: usize, name: &str, tone: [f32; 3], at: [f32; 2], size: [f32; 2]) {
        let layer = Object::new(name)
            .at(Vec3::new(at[0], at[1], 0.01))
            .scale(size[0], size[1], 1.0)
            .part("Sprite", sprite(tone))
            .inside(parent);
        self.scene.add(layer);
    }

    /// A strip along the top or the bottom of a 2D block that is `height`
    /// tall, `thick` world units wide.
    fn edge(
        &mut self,
        block: usize,
        name: &str,
        tone: [f32; 3],
        height: f32,
        thick: f32,
        top: bool,
    ) {
        // Never more than a part of a small block.
        let part = (thick / height).min(0.4);
        let middle = (0.5 - part * 0.5) * if top { 1.0 } else { -1.0 };
        self.layer(block, name, tone, [0.0, middle], [1.0, part]);
    }

    /// The ground of a world seen from above, around the middle of the plan:
    /// an island with room for plants around what `width` and `height` hold.
    pub fn floor(&mut self, width: f32, height: f32) {
        if self.flat() {
            self.island_2d(width, height);
            return;
        }
        let floor = Object::new("Ground").at(Vec3::new(0.0, -0.5, 0.0)).scale(
            width + MARGIN * 2.0,
            1.0,
            height + MARGIN * 2.0,
        );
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
        // Ground seen from the side in 2D shows its earth, with grass on top.
        let soil = self.flat() && self.plan == Plan::Side && look == Look::Ground;
        let skin = if soil { Look::Earth } else { look };
        let object = self.skin(object, "cube", skin).part("Collider", "()");
        let solid = self.scene.add(object);
        match (self.flat(), self.plan) {
            (true, Plan::Side) if soil => {
                self.edge(solid, "Grass", look.color(), size[1], GRASS_2D, true);
                let deep = if self.wide() { WIDE_EARTH_2D } else { EARTH_2D } / size[1];
                self.layer(
                    solid,
                    "Earth",
                    flat::DEEP_EARTH,
                    [0.0, -0.5 - deep * 0.5],
                    [1.0, deep],
                );
            }
            (true, Plan::Side) => self.edge(solid, "Top", look.lit(), size[1], EDGE_2D, true),
            (true, Plan::Ground) => {
                self.edge(solid, "Front", look.shaded(), size[1], EDGE_2D, false);
            }
            (false, _) => {}
        }
        solid
    }

    /// A 2D level of tiles, with a file of its own.
    pub fn level(&mut self, map: &TileMap) {
        const FILE: &str = "levels/level.tilemap.ron";
        self.file(FILE, map.to_ron());
        let level = Object::new("Level").part("Tilemap", format!("(map: {FILE:?})"));
        self.scene.add(level);
    }

    /// Grass and bushes along the far edge of ground seen from the side in
    /// 3D, between `left` and `right`.
    pub fn verge(&mut self, left: f32, right: f32) {
        if self.flat() {
            return;
        }
        let back = -(DEPTH - VERGE) * 0.5;
        let middle = (left + right) * 0.5;
        self.tufts(Vec3::new(middle, 0.0, back), right - left - 0.4, VERGE, 0.0);
        for (part, size) in [(0.12, 0.8), (0.55, 1.0), (0.9, 0.7)] {
            let x = left + (right - left) * part;
            self.bush(Vec3::new(x, 0.0, back - 0.1), size);
        }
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
        let mark = self.plate(name, look, at, [size, size]);
        if self.flat() {
            self.layer(mark, "Middle", look.shaded(), [0.0, 0.0], [0.55, 0.55]);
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
            return self.solid(name, Look::Crate, at, size, tall);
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
            let target = Object::new("Target")
                .at(self.spot(at))
                .scale(size[0], size[1], 1.0);
            let target = self.skin(target, "", Look::Target).part("Collider", "()");
            let target = self.scene.add(target);
            self.layer(
                target,
                "Ring",
                Look::White.color(),
                [0.0, 0.0],
                [0.66, 0.66],
            );
            let middle = Object::new("Middle")
                .at(Vec3::new(0.0, 0.0, 0.02))
                .scale(0.34, 0.34, 1.0)
                .part("Sprite", sprite(Look::Target.color()))
                .inside(target);
            self.scene.add(middle);
            return target;
        }
        let shape = format!("(shape: Box(size: ({}, {tall}, {})))", size[0], size[1]);
        let target = Object::new("Target")
            .at(self.spot(at) + Vec3::Y * tall * 0.5)
            .part("Collider", shape);
        let target = self.scene.add(target);
        let ball = size[0].min(size[1]);
        let post = tall - ball;
        for (name, mesh, look, height, size) in [
            (
                "Post",
                "cylinder",
                Look::Dark,
                post * 0.5,
                [0.16, post, 0.16],
            ),
            ("Ball", "sphere", Look::Target, tall - ball * 0.5, [ball; 3]),
            (
                "Band",
                "cylinder",
                Look::White,
                tall - ball * 0.5,
                [ball * 1.03, ball * 0.24, ball * 1.03],
            ),
        ] {
            let part = Object::new(name)
                .at(Vec3::Y * (height - tall * 0.5))
                .scale(size[0], size[1], size[2]);
            let part = self.mesh(part, mesh, look);
            self.scene.add(part.inside(target));
        }
        target
    }

    /// A coin, gem or the like that the player collects by touching it.
    pub fn pickup(&mut self, name: &str, look: Look, at: [f32; 2]) {
        if self.flat() {
            // A square on its corner. A sprite that turns would only get thinner.
            let item = Object::new(name)
                .at(self.spot(at))
                .rotation(Quat::from_rotation_z(FRAC_PI_2 * 0.5))
                .scale(ITEM_SIZE, ITEM_SIZE, ITEM_SIZE);
            let item = self
                .skin(item, "", look)
                .part("Collider", "(sensor: true)")
                .script("pickup", &[("turn_speed", 0.0.into())]);
            let item = self.scene.add(item);
            self.layer(item, "Shine", look.lit(), [0.0, 0.0], [0.5, 0.5]);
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
            Look::Gold => {
                let coin = Object::new("Gold")
                    .rotation(Quat::from_rotation_x(FRAC_PI_2))
                    .scale(COIN, COIN * 0.15, COIN);
                self.mesh(coin, "cylinder", look)
            }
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
        let bullet = Object::new("Bullet").scale(0.25, 0.25, 0.25);
        let bullet = self
            .skin(bullet, "sphere", Look::Accent)
            .part("Collider", "(shape: Sphere(radius: 0.5), sensor: true)")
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
            // A darker rim around every block.
            let block = Object::new("Block").at(self.spot(at));
            let block = block
                .part("Sprite", sprite(Look::Block.shaded()))
                .part("Dimension", "D2")
                .part("Collider", "()");
            let block = self.scene.add(block);
            self.layer(
                block,
                "Face",
                Look::Block.color(),
                [0.0, 0.0],
                [BRICK_2D; 2],
            );
            return block;
        }
        let lift = match self.plan {
            Plan::Ground => Vec3::Y * (0.5 + level),
            Plan::Side => Vec3::ZERO,
        };
        let block = Object::new("Block")
            .at(self.spot(at) + lift)
            .part("Collider", "()");
        let block = self.scene.add(block);
        let shown = Object::new("Brick").scale(BRICK, BRICK, BRICK);
        // Keeps its edges hard instead of melting into its neighbors.
        let shown = self
            .mesh(shown, "cube", Look::Block)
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
                let player = Object::new("Player")
                    .at(self.spot(at) + Vec3::new(0.0, 0.6, 0.5))
                    .scale(0.8, 1.1, 1.0);
                self.skin(player, "", Look::Player)
                    .part("Collider", "()")
                    .part("CharacterController", "()")
                    .part("Footsteps", "()")
                    .script("run", &[])
            }
            (true, Plan::Ground) => {
                let player = Object::new("Player")
                    .at(self.spot(at) + Vec3::Z * 0.5)
                    .scale(0.8, 0.8, 1.0);
                self.skin(player, "", Look::Player)
                    .part("Collider", "(shape: Sphere(radius: 0.5))")
                    .part(
                        "RigidBody",
                        "(gravity_scale: 0.0, lock_rotation: (false, false, true))",
                    )
                    .script("walk_2d", &[])
            }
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
                .at(self.spot(at))
                .scale(size, size, 1.0);
            let player = self.skin(player, "", Look::Player).part("Collider", "()");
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
                "(projection: Orthographic(height: {view}), sky: false, clear: Some({}))",
                color(self.sky_2d())
            );
            return Object::new("Camera")
                .at(Vec3::new(place.x, place.y, 0.0))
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
                ],
                _ => &[],
            };
            let camera = self.camera_object(player).script("camera_2d", values);
            self.scene.add(camera);
            return;
        }
        let camera = match self.recipe.camera {
            Some(Camera::FirstPerson) => self.first_person(rig, player).script(true),
            Some(Camera::ThirdPerson) | None => self.third_person(rig, player).script(true),
            // Starts where the player can be seen.
            Some(Camera::Both) => {
                let (first, third) = (
                    self.first_person(rig, player),
                    self.third_person(rig, player),
                );
                self.help("Change view", "V");
                let switch = match self.recipe.language {
                    // It finds them by their class.
                    Language::CSharp => Vec::new(),
                    _ => vec![("first", first.name.into()), ("second", third.name.into())],
                };
                let camera = third.script(true);
                let (name, values) = first.settings(false);
                camera.script(name, &values).script("switch_view", &switch)
            }
        };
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

    fn third_person(&mut self, rig: Rig, player: Vec3) -> View {
        let offset = match self.recipe.angle {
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
        let interface = self.interface();
        let mut status = Object::interface(name, "(anchor: TopRight, position: (-28, 20))")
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
        if self.recipe.camera == Some(Camera::Both) {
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
    pub fn finish(mut self) -> BTreeMap<String, String> {
        if !self.help.is_empty() {
            let interface = self.interface();
            let text = self.help.join("\n");
            let help = Object::interface("Help", "(anchor: TopLeft, position: (28, 20))")
                .part(
                    "UiText",
                    format!("(text: {text:?}, size: 20, align: TopLeft, outline: 2)"),
                )
                .inside(interface);
            self.scene.add(help);
        }
        if !self.scenery.is_empty() {
            let group = self.scene.add(Object::new("Scenery"));
            for object in std::mem::take(&mut self.scenery) {
                self.scene.add(object.inside(group));
            }
        }
        let scene = std::mem::take(&mut self.scene);
        self.take_scripts(&scene);
        let text = scene.text(self.recipe.language);
        self.files.insert(SCENE.into(), text);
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
            let body = Object::new("Body")
                .scale(0.95, 0.8, 1.0)
                .part("Sprite", sprite(Look::Slime.color()));
            let body = self.scene.add(body.inside(slime));
            for (name, tone, at, size) in [
                ("Shade", Look::Slime.shaded(), [0.0, -0.4], [1.0, 0.2]),
                ("Shine", Look::Slime.lit(), [-0.18, 0.36], [0.4, 0.12]),
                ("Eye", Look::White.color(), [-0.2, 0.08], [0.24, 0.32]),
                ("Eye", Look::White.color(), [0.2, 0.08], [0.24, 0.32]),
                ("Mouth", Look::Dark.color(), [0.0, -0.2], [0.26, 0.08]),
            ] {
                self.layer(body, name, tone, at, size);
            }
            for x in [-0.17, 0.23] {
                let pupil = Object::new("Pupil")
                    .at(Vec3::new(x, 0.05, 0.02))
                    .scale(0.11, 0.17, 1.0)
                    .part("Sprite", sprite(Look::Dark.color()))
                    .inside(body);
                self.scene.add(pupil);
            }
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
            Vec3::ZERO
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
            let board = Object::new("Board")
                .scale(0.8, 0.6, 1.0)
                .part("Sprite", sprite(Look::Band.color()))
                .inside(sign);
            let board = self.scene.add(board);
            self.layer(board, "Face", Look::Crate.color(), [0.0, 0.0], [0.84, 0.76]);
            self.layer(board, "Line", Look::Band.color(), [0.0, 0.12], [0.6, 0.12]);
            self.layer(board, "Line", Look::Band.color(), [0.0, -0.14], [0.6, 0.12]);
            return;
        }
        // Around the middle of the sign, whose foot is `lift` below.
        for (name, look, height, size) in [
            ("Post", Look::Band, -0.15, [0.14, 1.1, 0.14]),
            ("Board", Look::Crate, 0.5, [1.2, 0.7, 0.12]),
        ] {
            let part = Object::new(name)
                .at(Vec3::Y * height)
                .scale(size[0], size[1], size[2]);
            let part = self.mesh(part, "cube", look);
            self.scene.add(part.inside(sign));
        }
    }
}

/// How far a cube is tilted so that it stands on a corner: the angle between
/// its diagonal and an edge.
const CORNER_UP: f32 = 0.9553;
