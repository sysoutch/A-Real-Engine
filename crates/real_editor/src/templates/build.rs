//! The pieces that all game types are put together from: the level, the
//! player, the camera and what is drawn on top. A game says where things are
//! on a plan, and this decides what that means in 2D and in 3D.

use std::collections::BTreeMap;
use std::f32::consts::FRAC_PI_2;

use real_engine::prelude::*;

use super::files;
use super::options::{Angle, Camera, Platform, Recipe};
use super::scene::{color, Object, Scene, Value};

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
const SKY_2D: [f32; 3] = [0.10, 0.12, 0.17];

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

/// What something looks like: a material in 3D, a color in 2D.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Look {
    Ground,
    Wall,
    Player,
    Accent,
    Gold,
    Gem,
    Target,
    Crate,
    Mark,
    Block,
    Dark,
}

impl Look {
    fn name(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Wall => "wall",
            Self::Player => "player",
            Self::Accent => "accent",
            Self::Gold => "gold",
            Self::Gem => "gem",
            Self::Target => "target",
            Self::Crate => "crate",
            Self::Mark => "mark",
            Self::Block => "block",
            Self::Dark => "dark",
        }
    }

    /// As a color picker shows it.
    fn color(self) -> [f32; 3] {
        match self {
            Self::Ground => [0.33, 0.52, 0.33],
            Self::Wall => [0.46, 0.49, 0.56],
            Self::Player => [0.18, 0.47, 0.95],
            Self::Accent => [1.0, 0.86, 0.35],
            Self::Gold => [1.0, 0.74, 0.12],
            Self::Gem => [0.25, 0.85, 0.9],
            Self::Target => [0.9, 0.26, 0.22],
            Self::Crate => [0.72, 0.5, 0.28],
            Self::Mark => [0.2, 0.75, 0.45],
            Self::Block => [0.86, 0.56, 0.3],
            Self::Dark => [0.1, 0.1, 0.12],
        }
    }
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
}

/// A button on a touch screen. Its name is what `controls.lua` asks for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Button {
    Left,
    Right,
    Up,
    Down,
    Jump,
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
        }
    }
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
        }
    }

    pub fn flat(&self) -> bool {
        self.recipe.two_d()
    }

    /// Whether the mouse turns the camera, at least in one of its views.
    pub fn looks_around(&self) -> bool {
        let first = matches!(self.recipe.camera, Some(Camera::FirstPerson | Camera::Both));
        first || self.recipe.angle == Some(Angle::Free)
    }

    // -------------------------------------------------------------------- level

    /// Says how the places of this game are meant. In 3D, a world seen from the
    /// side gets a sun and no floor, one seen from above gets `floor`.
    pub fn lay_out(&mut self, plan: Plan) {
        self.plan = plan;
        if !self.flat() {
            self.sun();
            // A level seen from the side goes to the right.
            self.heading = if plan == Plan::Side { -90.0 } else { 0.0 };
        }
    }

    fn sun(&mut self) {
        let sun = Object::new("Sun")
            .at(Vec3::new(0.0, 8.0, 0.0))
            .rotation(Quat::from_xyzw(-0.42, 0.28, 0.14, 0.85).normalize())
            .part("DirectionalLight", "()");
        self.scene.add(sun);
    }

    /// Where a place of the plan is in the world, on the ground.
    pub fn spot(&self, [x, y]: [f32; 2]) -> Vec3 {
        match (self.flat(), self.plan) {
            (false, Plan::Ground) => Vec3::new(x, 0.0, -y),
            _ => Vec3::new(x, y, 0.0),
        }
    }

    fn material(&mut self, look: Look) -> String {
        let name = format!("materials/{}.material.ron", look.name());
        let text = format!(
            "(\n    surface: Lit,\n    color: {},\n    params: (0.0, 0.9, 0.0, 0.0),\n)\n",
            color(look.color())
        );
        self.files.insert(name.clone(), text);
        name
    }

    /// What makes an object visible: a mesh in 3D, a sprite in 2D.
    fn skin(&mut self, object: Object, mesh: &str, look: Look) -> Object {
        if self.flat() {
            let sprite = format!("(color: {})", color(look.color()));
            return object.part("Sprite", sprite).part("Dimension", "D2");
        }
        let material = self.material(look);
        object.part(
            "MeshRenderer",
            format!("(mesh: {mesh:?}, material: {material:?})"),
        )
    }

    /// The ground of a world seen from above, around the middle of the plan.
    pub fn floor(&mut self, width: f32, height: f32) {
        if self.flat() {
            let floor = Object::new("Ground")
                .at(Vec3::new(0.0, 0.0, -1.0))
                .scale(width, height, 1.0)
                .part(
                    "Sprite",
                    format!("(color: {})", color(Look::Ground.color())),
                );
            self.scene.add(floor);
        } else {
            let floor = Object::new("Ground")
                .at(Vec3::new(0.0, -0.5, 0.0))
                .scale(width, 1.0, height);
            let floor = self
                .skin(floor, "cube", Look::Ground)
                .part("Collider", "()");
            self.scene.add(floor);
        }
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
        let object = self.skin(object, "cube", look).part("Collider", "()");
        self.scene.add(object)
    }

    /// A flat mark on the ground that nothing bumps into.
    pub fn mark(&mut self, name: &str, look: Look, at: [f32; 2], size: f32) -> usize {
        let object = match self.flat() {
            true => Object::new(name)
                .at(self.spot(at) - Vec3::Z * 0.5)
                .scale(size, size, 1.0),
            false => Object::new(name)
                .at(self.spot(at) + Vec3::Y * 0.02)
                .scale(size, 0.04, size),
        };
        let object = self.skin(object, "cube", look);
        self.scene.add(object)
    }

    /// Something small that notices when it is touched, such as a coin.
    pub fn item(&mut self, name: &str, look: Look, at: [f32; 2]) -> Object {
        let lift = match (self.flat(), self.plan) {
            (false, Plan::Ground) => Vec3::Y * ITEM_HEIGHT,
            _ => Vec3::ZERO,
        };
        // Standing on a corner, so that turning it shows.
        let tilt = match self.flat() {
            true => Quat::from_rotation_z(FRAC_PI_2 * 0.5),
            false => Quat::from_euler(EulerRot::XYZ, 0.8, 0.0, 0.6),
        };
        let object = Object::new(name)
            .at(self.spot(at) + lift)
            .rotation(tilt)
            .scale(ITEM_SIZE, ITEM_SIZE, ITEM_SIZE);
        self.skin(object, "cube", look)
            .part("Collider", "(sensor: true)")
    }

    /// A coin, gem or the like that the player collects.
    pub fn pickup(&mut self, name: &str, look: Look, at: [f32; 2]) {
        // A sprite that turns would only get thinner.
        let turn = if self.flat() { 0.0 } else { 120.0 };
        let item = self
            .item(name, look, at)
            .script("pickup", &[("turn_speed", turn.into())]);
        self.scene.add(item);
    }

    /// A file with one object that scripts can add to the game.
    pub fn prefab(&mut self, file: &str, object: Object) {
        let mut prefab = Scene::default();
        prefab.add(object);
        self.take_scripts(&prefab);
        self.files
            .insert(format!("prefabs/{file}.prefab.ron"), prefab.text());
    }

    /// A small ball that flies, for `shoot.lua`.
    pub fn bullet_prefab(&mut self) {
        let bullet = Object::new("Bullet").scale(0.25, 0.25, 0.25);
        let bullet = self
            .skin(bullet, "sphere", Look::Accent)
            .part("Collider", "(shape: Sphere(radius: 0.5), sensor: true)")
            .part("RigidBody", "(gravity_scale: 0.0, additional_mass: 0.1)")
            .script("bullet", &[]);
        self.prefab("bullet", bullet);
    }

    /// A block of one meter, for `blocks.lua`.
    pub fn block_prefab(&mut self) {
        let block = self
            .skin(Object::new("Block"), "cube", Look::Block)
            .part("Collider", "()");
        self.prefab("block", block);
    }

    // ------------------------------------------------------------------- player

    /// Someone who walks: with jumps where there is gravity.
    pub fn player(&mut self, at: [f32; 2]) -> usize {
        match (self.flat(), self.plan) {
            (false, _) => self.player_3d(at),
            (true, Plan::Side) => {
                // `at` is where the feet are.
                let player = Object::new("Player")
                    .at(self.spot(at) + Vec3::new(0.0, 0.6, 0.5))
                    .scale(0.8, 1.1, 1.0);
                let player = self
                    .skin(player, "", Look::Player)
                    .part("Collider", "()")
                    .part("CharacterController", "()")
                    .script("run", &[]);
                self.scene.add(player)
            }
            (true, Plan::Ground) => {
                let player = Object::new("Player")
                    .at(self.spot(at) + Vec3::Z * 0.5)
                    .scale(0.8, 0.8, 1.0);
                let player = self
                    .skin(player, "", Look::Player)
                    .part("Collider", "(shape: Sphere(radius: 0.5))")
                    .part(
                        "RigidBody",
                        "(gravity_scale: 0.0, lock_rotation: (false, false, true))",
                    )
                    .script("walk_2d", &[]);
                self.scene.add(player)
            }
        }
    }

    fn player_3d(&mut self, at: [f32; 2]) -> usize {
        let camera = self.recipe.camera;
        let side_only =
            camera == Some(Camera::ThirdPerson) && self.recipe.angle == Some(Angle::Side);
        let player = Object::new("Player")
            .at(self.spot(at) + Vec3::Y * PLAYER_HEIGHT)
            .part("Collider", "(shape: Capsule(radius: 0.5, height: 2.0))")
            .part("CharacterController", "()")
            .script("walk", &[("side_only", side_only.into())]);
        let player = self.scene.add(player);
        // The body is its own object, so that it can turn and hide without
        // the player's place changing.
        let ahead = Quat::from_rotation_y(self.heading.to_radians());
        let body = Object::new("Body").rotation(ahead);
        let body = self.skin(body, "capsule", Look::Player);
        let body = self.scene.add(body.inside(player));
        let face = Object::new("Face")
            .at(Vec3::new(0.0, 0.5, -0.42))
            .scale(0.6, 0.22, 0.3);
        let face = self.skin(face, "cube", Look::Accent);
        self.scene.add(face.inside(body));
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

    pub fn kart(&mut self, at: [f32; 2]) -> usize {
        if self.flat() {
            let kart = Object::new("Player")
                .at(self.spot(at) + Vec3::Z * 0.5)
                .part(
                    "Sprite",
                    format!("(size: (0.7, 1.1), color: {})", color(Look::Player.color())),
                )
                .part("Dimension", "D2")
                .part(
                    "Collider",
                    "(shape: Box(size: (0.7, 1.1, 1.0)), friction: 0.0)",
                )
                .part("RigidBody", "(gravity_scale: 0.0)")
                .script(
                    "kart",
                    &[
                        ("two_d", true.into()),
                        ("top_speed", 9.0.into()),
                        ("turn_speed", 170.0.into()),
                    ],
                );
            let kart = self.scene.add(kart);
            let nose = Object::new("Nose")
                .at(Vec3::new(0.0, 0.3, 0.1))
                .scale(0.5, 0.25, 1.0)
                .part(
                    "Sprite",
                    format!("(color: {})", color(Look::Accent.color())),
                );
            self.scene.add(nose.inside(kart));
            return kart;
        }
        let kart = Object::new("Player")
            .at(self.spot(at) + Vec3::Y * 0.45)
            .part(
                "Collider",
                "(shape: Box(size: (1.2, 0.7, 2.0)), friction: 0.0)",
            )
            .part("RigidBody", "(lock_rotation: (true, false, true))")
            .script("kart", &[]);
        let kart = self.scene.add(kart);
        let mut part = |name: &str, look, at: [f32; 3], size: [f32; 3], mesh: &str| {
            let mut part = Object::new(name)
                .at(at.into())
                .scale(size[0], size[1], size[2]);
            if mesh == "cylinder" {
                // Wheels lie on their side.
                part = part.rotation(Quat::from_rotation_z(FRAC_PI_2));
            }
            let part = self.skin(part, mesh, look);
            self.scene.add(part.inside(kart));
        };
        part(
            "Chassis",
            Look::Player,
            [0.0, 0.0, 0.0],
            [1.2, 0.4, 2.0],
            "cube",
        );
        part(
            "Seat",
            Look::Accent,
            [0.0, 0.35, 0.45],
            [0.8, 0.5, 0.5],
            "cube",
        );
        for (x, z) in [(-0.7, -0.65), (0.7, -0.65), (-0.7, 0.65), (0.7, 0.65)] {
            part(
                "Wheel",
                Look::Dark,
                [x, -0.1, z],
                [0.55, 0.25, 0.55],
                "cylinder",
            );
        }
        kart
    }

    // ------------------------------------------------------------------- camera

    fn camera_object(&self, place: Vec3) -> Object {
        if self.flat() {
            let camera = format!(
                "(projection: Orthographic(height: {FLAT_VIEW}), sky: false, clear: Some({}))",
                color(SKY_2D)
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
            let camera = self.camera_object(player).script("camera_2d", &[]);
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
                let switch = [("first", first.name.into()), ("second", third.name.into())];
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
            Rig::Kart => {
                let seat = player + Vec3::Y * 1.1;
                View {
                    name: "seat",
                    values: Vec::new(),
                    object: self.camera_object(seat).looking_at(seat - Vec3::Z),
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

    fn interface(&mut self) -> usize {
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
        for button in buttons {
            let (name, icon, corner, (right, up)) = button.layout(four_way);
            let step = BUTTON + BUTTON_GAP;
            let side = if corner == "BottomLeft" { 1.0 } else { -1.0 };
            let (x, y) = (side * (EDGE + right * step), -(EDGE + up * step));
            let element =
                format!("(anchor: {corner}, position: ({x}, {y}), size: ({BUTTON}, {BUTTON}))");
            let button = Object::interface(name, &element)
                .part("UiPanel", "(color: (0.02, 0.03, 0.05, 0.45), corner: 48)")
                .part(
                    "UiIcon",
                    format!("(name: {icon:?}, filled: true, size: 44)"),
                )
                .part("UiButton", "(keyboard: false)")
                .inside(touch);
            self.scene.add(button);
        }
    }

    // -------------------------------------------------------------------- files

    fn take_scripts(&mut self, scene: &Scene) {
        let mut wanted: Vec<_> = scene.scripts().collect();
        while let Some(name) = wanted.pop() {
            let file = format!("scripts/{name}.lua");
            if self.files.contains_key(&file) {
                continue;
            }
            let text = files::script(name);
            wanted.extend(files::required(text));
            self.files.insert(file, text.into());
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
                    format!("(text: {text:?}, size: 20, align: TopLeft, outline: 1)"),
                )
                .inside(interface);
            self.scene.add(help);
        }
        let scene = std::mem::take(&mut self.scene);
        self.take_scripts(&scene);
        self.files.insert(SCENE.into(), scene.text());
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
        let board = match self.flat() {
            true => Object::new("Board").scale(0.8, 0.8, 1.0),
            false => Object::new("Board").scale(1.0, 1.4, 0.2),
        };
        let board = self.skin(board, "cube", Look::Crate);
        self.scene.add(board.inside(sign));
    }
}
