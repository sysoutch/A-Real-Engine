//! What stands in the 3D worlds: ground, trees, rocks, walls, fires and people. All of
//! it is made from numbers, so a project can change every part of it.

use real_engine::prelude::*;

use super::build::Build;
use super::land::{Land, WATER_LEVEL};
use super::looks::{self, Look};
use super::scene::{number, vector, Object, Scene};
use super::theme::{Theme, Wall};

/// Prefabs of things that a world has several of.
const FIRE: &str = "prefabs/fire_bowl.prefab.ron";
const TORCH: &str = "prefabs/torch.prefab.ron";

/// A flame, as `fire` in `real_particles` has it.
pub(super) const FLAME: &str = "(settings: (rate: 46, prewarm: 1.5, max_particles: 120, shape: Cone(angle: 0.12, radius: 0.2), \
     lifetime: (min: 0.45, max: 1.05), speed: (min: 0.7, max: 1.5), gravity: (0, 1.5, 0), drag: 0.8, \
     turbulence: 0.9, turbulence_size: 0.8, size: (min: 0.65, max: 1.2), \
     size_curve: [(0, 0.55), (0.25, 1), (1, 0.45)], \
     color: [(0, (1, 0.57, 0.107, 0)), (0.12, (1, 0.448, 0.055, 0.6)), (0.45, (1, 0.147, 0.009, 0.5)), \
     (0.8, (0.692, 0.022, 0.002, 0.22)), (1, (0.214, 0.004, 0.002, 0))], brightness: (min: 0.65, max: 1), \
     rotation: (min: -0.28, max: 0.28), spin: (min: -0.5, max: 0.5), mirror: true, picture: Flame, \
     blend: Additive, soft: 0.25))";

/// What floats in the air of a whole world.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Air {
    /// Seeds in the light.
    Pollen,
    Snow,
    Leaves,
    /// Glowing dots between trees.
    Fireflies,
}

impl Air {
    /// The size of the box it is made in, how high that is, and the settings.
    fn settings(self, [wide, deep]: [f32; 2]) -> (f32, String) {
        self.inside(|high| format!("shape: Box(size: ({wide}, {high}, {deep}))"))
    }

    /// The same for a 2D world, which is made everywhere in the picture.
    pub(super) fn settings_2d(self, [wide, tall]: [f32; 2]) -> String {
        self.inside(|_| format!("shape: Box(size: ({wide}, {tall}, 0.1))"))
            .1
    }

    fn inside(self, shape: impl Fn(f32) -> String) -> (f32, String) {
        match self {
            Self::Pollen => (
                1.8,
                format!(
                    "(settings: (rate: 14, prewarm: 8, max_particles: 130, {}, lifetime: (min: 6, max: 9), \
                     speed: (min: 0, max: 0.1), wind: (0.25, 0.05, 0.1), turbulence: 0.5, turbulence_size: 2, \
                     size: (min: 0.03, max: 0.07), color: [(0, (1, 0.93, 0.7, 0)), (0.2, (1, 0.93, 0.7, 0.8)), \
                     (0.8, (1, 0.93, 0.7, 0.8)), (1, (1, 0.93, 0.7, 0))], soft: 0.1))",
                    shape(3.0)
                ),
            ),
            Self::Snow => (
                11.0,
                format!(
                    "(settings: (rate: 90, prewarm: 10, max_particles: 1000, {}, lifetime: (min: 9, max: 11), \
                     speed: (min: 0, max: 0), drag: 2, wind: (0.5, -1.2, 0.1), turbulence: 0.7, \
                     turbulence_size: 2.5, size: (min: 0.05, max: 0.12), color: [(0, (0.95, 0.97, 1, 0)), \
                     (0.08, (0.95, 0.97, 1, 0.95)), (0.85, (0.95, 0.97, 1, 0.95)), (1, (0.95, 0.97, 1, 0))], \
                     soft: 0.1))",
                    shape(0.5)
                ),
            ),
            Self::Leaves => (
                7.0,
                format!(
                    "(settings: (rate: 7, prewarm: 9, max_particles: 80, {}, lifetime: (min: 7, max: 9), \
                     speed: (min: 0, max: 0.2), drag: 1.5, wind: (0.7, -0.8, 0.2), turbulence: 1.4, \
                     turbulence_size: 2, size: (min: 0.09, max: 0.17), rotation: (min: 0, max: 6.28), \
                     spin: (min: -2.5, max: 2.5), picture: Paper, mirror: true, \
                     color: [(0, (0.75, 0.24, 0.03, 0)), (0.1, (0.75, 0.24, 0.03, 1)), \
                     (0.9, (0.62, 0.32, 0.04, 1)), (1, (0.62, 0.32, 0.04, 0))]))",
                    shape(3.0)
                ),
            ),
            Self::Fireflies => (
                1.2,
                format!(
                    "(settings: (rate: 9, prewarm: 6, max_particles: 60, {}, lifetime: (min: 4, max: 7), \
                     speed: (min: 0, max: 0.2), turbulence: 1.2, turbulence_size: 1.5, \
                     size: (min: 0.07, max: 0.13), color: [(0, (0.75, 1, 0.25, 0)), (0.3, (0.75, 1, 0.25, 1)), \
                     (0.5, (0.75, 1, 0.25, 0.2)), (0.7, (0.75, 1, 0.25, 1)), (1, (0.75, 1, 0.25, 0))], \
                     blend: Additive, soft: 0.1))",
                    shape(1.6)
                ),
            ),
        }
    }
}

fn turned(degrees: f32) -> Quat {
    Quat::from_rotation_y(degrees.to_radians())
}

/// A number from 0 to 1 that belongs to a place.
fn chance(x: f32, z: f32) -> f32 {
    ((x * 12.9898 + z * 78.233).sin() * 43_758.547)
        .fract()
        .abs()
}

/// The settings of a `Prop` in the stone of a world. `size` is width, height and depth.
fn stone(wall: &Wall, size: Vec3, top: bool) -> String {
    // The parts of a color picker's color, as components have them.
    let plain = |tone: [f32; 3]| vector(srgb(tone[0], tone[1], tone[2]).truncate());
    let mut text = format!(
        "(kind: Block, size: {}, body: {}, color: {}, moss: {}",
        vector(size),
        wall.body,
        plain(wall.color),
        number(wall.moss),
    );
    text += &match (top, wall.top_color) {
        (false, _) => ", top: Bare".into(),
        (true, None) => format!(", top: {}", wall.top),
        (true, Some(tone)) => format!(", top: {}, top_color: {}", wall.top, plain(tone)),
    };
    // What lies on a narrow wall must not be thicker than the wall is high.
    if top && size.min_element() < 1.2 {
        text += ", thick: 0.18, hang: 0.35";
    }
    text + ")"
}

impl Build<'_> {
    pub(super) fn theme(&self) -> &'static Theme {
        Theme::of(self.recipe.game)
    }

    pub(super) fn land(&self) -> &'static Land {
        Land::of(self.recipe.game)
    }

    /// A place on the ground, by X and Z.
    pub(super) fn on_land(&self, x: f32, z: f32) -> Vec3 {
        Vec3::new(x, self.land().at(x, z), z)
    }

    /// The ground of a 3D world with what grows on it.
    pub(super) fn island(&mut self) {
        let (land, theme) = (self.land(), self.theme());
        self.file(looks::LAND, theme.land());
        let grass = match theme.meadow() {
            Some(meadow) => {
                self.file(looks::MEADOW, meadow);
                format!(
                    "grass: Some({:?}), grass_height: 0.3, grass_amount: 26",
                    looks::MEADOW
                )
            }
            None => "grass: None".into(),
        };
        let ground = Object::new("Ground")
            .at(Vec3::new(land.middle[0], 0.0, land.middle[1]))
            .part(
                "Terrain",
                format!(
                    "(ground: {:?}, material: {:?}, {grass})",
                    land.file,
                    looks::LAND
                ),
            );
        self.scene.add(ground);
    }

    /// Trees that suit the world: X, Z and how tall each is.
    pub fn trees(&mut self, places: &[[f32; 3]]) {
        let kinds = self.theme().trees;
        for (index, [x, z, tall]) in places.iter().copied().enumerate() {
            let kind = kinds[(index + (chance(x, z) * 2.0) as usize) % kinds.len()];
            let wide = tall * if kind.contains("Fir") { 0.62 } else { 0.88 };
            let settings = format!(
                "({kind}, height: {}, width: {}, trunk: {})",
                number(tall),
                number(wide),
                number(tall * 0.045)
            );
            let tree = Object::new("Tree")
                .at(self.on_land(x, z) - Vec3::Y * 0.08)
                .rotation(turned(chance(z, x) * 360.0))
                .part("Plant", settings);
            self.decorate(tree);
        }
    }

    /// Bushes: X, Z and how large each is. Nothing bumps into them.
    pub fn bushes(&mut self, places: &[[f32; 3]]) {
        let kind = self.theme().bush;
        for [x, z, size] in places.iter().copied() {
            // A few that differ, so that no row of them looks copied.
            let seed = (chance(x, z) * 3.0) as u32 + 1;
            let bush = Object::new("Bush")
                .at(self.on_land(x, z))
                .scale(size, size, size)
                .part("Plant", format!("({kind}, seed: {seed})"));
            self.decorate(bush);
        }
    }

    /// Rocks that lie around: X, Z and how wide each is.
    pub fn rocks(&mut self, places: &[[f32; 3]]) {
        for [x, z, size] in places.iter().copied() {
            let seed = (chance(x, z) * 5.0) as u32 + 1;
            let high = 0.55 + chance(z, x) * 0.35;
            let shape = vector(Vec3::new(size, size * high, size * 0.85));
            let top = if self.theme().wall.top == "Snow" {
                ", top: Snow"
            } else {
                ""
            };
            let at = self.on_land(x, z) - Vec3::Y * size * 0.1;
            self.thing(
                "Rock",
                &format!("(kind: Rock, seed: {seed}, size: {shape}{top})"),
                at,
                chance(x, z) * 360.0,
            );
        }
    }

    /// Something made from numbers that stands at a place, turned by some degrees.
    /// `prop` are its settings.
    pub fn thing(&mut self, name: &str, prop: &str, at: Vec3, turn: f32) {
        let thing = Object::new(name)
            .at(at)
            .rotation(turned(turn))
            .part("Prop", prop);
        self.decorate(thing);
    }

    /// The same on the ground.
    pub fn stands(&mut self, name: &str, prop: &str, [x, z]: [f32; 2], turn: f32) {
        self.thing(name, prop, self.on_land(x, z), turn);
    }

    /// Stone of this world with its foot at `foot`. `top` is whether something
    /// lies on it, such as grass.
    pub fn stone_block(&mut self, name: &str, foot: Vec3, size: Vec3, top: bool) -> usize {
        let block = Object::new(name)
            .at(foot)
            .part("Prop", stone(&self.theme().wall, size, top));
        self.scene.add(block)
    }

    /// A bowl with a fire in it, that gives light.
    pub fn fire(&mut self, at: Vec3) {
        self.flames(FIRE, "Fire bowl", at, 0.0);
    }

    /// A torch on a wall. It looks to where `turn` points, from positive Z.
    pub fn torch(&mut self, at: Vec3, turn: f32) {
        self.flames(TORCH, "Torch", at, turn);
    }

    fn flames(&mut self, file: &'static str, name: &str, at: Vec3, turn: f32) {
        let (prop, fire, size, shine) = match file {
            FIRE => (
                "(kind: Brazier)",
                Vec3::Y * 1.3,
                0.85,
                "intensity: 18, range: 12",
            ),
            _ => (
                "(kind: Torch, solid: false)",
                Vec3::new(0.0, 0.88, 0.22),
                0.4,
                "intensity: 8, range: 8",
            ),
        };
        let mut prefab = Scene::default();
        let holder = prefab.add(Object::new(name).part("Prop", prop));
        let flame = Object::new("Flame")
            .at(fire)
            .scale(size, size, size)
            .part("ParticleEmitter", FLAME);
        prefab.add(flame.inside(holder));
        let glow = Object::new("Glow")
            .at(fire + Vec3::new(0.0, 0.6, 0.1))
            .part("PointLight", format!("(color: (1, 0.5, 0.18), {shine})"));
        prefab.add(glow.inside(holder));
        let short = file.trim_start_matches("prefabs/");
        self.prefab(short.trim_end_matches(".prefab.ron"), prefab);
        let object = Object::new(name)
            .at(at)
            .rotation(turned(turn))
            .made_from(file);
        self.decorate(object);
    }

    /// A path on the ground through some places, as X and Z. `more` are other
    /// settings of a `Pathway`.
    pub fn path(&mut self, name: &str, points: &[[f32; 2]], width: f32, more: &str) {
        let points = points
            .iter()
            .map(|[x, z]| vector(self.on_land(*x, *z)))
            .collect::<Vec<_>>();
        let path = Object::new(name).part(
            "Pathway",
            format!("(points: [{}], width: {width}, {more})", points.join(", ")),
        );
        self.decorate(path);
    }

    /// Someone who only stands there. `looks` are settings of a `Figure`.
    pub fn someone(&mut self, name: &str, looks: &str, clip: &str, [x, z]: [f32; 2], turn: f32) {
        let someone = Object::new(name)
            .at(self.on_land(x, z))
            .rotation(turned(turn))
            .part("Figure", looks)
            .part(
                "AnimationPlayer",
                format!("(model: \"Person\", clip: {clip:?})"),
            );
        self.decorate(someone);
    }

    /// What floats in the air around a place, over `size` meters.
    pub fn air(&mut self, air: Air, [x, z]: [f32; 2], size: [f32; 2]) {
        let (high, settings) = air.settings(size);
        let object = Object::new(&format!("{air:?}"))
            .at(Vec3::new(x, high, z))
            .part("ParticleEmitter", settings);
        self.decorate(object);
    }

    /// A box that is only looked at, or, with a `Collider`, stood on.
    pub fn slab(&mut self, name: &str, look: Look, at: Vec3, size: Vec3, solid: bool) {
        let slab = Object::new(name).at(at).scale(size.x, size.y, size.z);
        // Keeps its edges hard instead of melting into its neighbors.
        let slab = self
            .mesh(slab, "cube", look)
            .part("EdgeBlend", "(amount: 0)");
        self.decorate(match solid {
            true => slab.part("Collider", "()"),
            false => slab,
        });
    }

    /// Islands with firs at the horizon: X, Z, size and turn.
    pub fn far_islands(&mut self, places: &[[f32; 4]]) {
        for [x, z, size, turn] in places.iter().copied() {
            self.rock_island(Vec3::new(x, WATER_LEVEL, z), size, turn, false);
        }
    }
}
