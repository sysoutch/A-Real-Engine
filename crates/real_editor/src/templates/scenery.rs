//! What is around a level and gives it a mood: sky, fog and shadows, water
//! and hills in 3D, a backdrop in 2D, and plants where nobody walks.

use std::f32::consts::FRAC_PI_4;

use real_engine::prelude::*;

use super::build::{sprite, Build, Plan};
use super::looks::{self, flat, Look, LAKE, MEADOW, WATER};
use super::options::Game;
use super::scene::{color, Object};

/// How far the ground of a 3D world goes on behind its walls, so that grass
/// and bushes have room there.
pub const MARGIN: f32 = 5.0;
/// Where the water around a 3D world lies. The ground is one meter thick, so
/// its sides show above the water.
const WATER_LEVEL: f32 = -0.7;
const LAKE_BED: f32 = -4.0;
/// The water mesh is 20 meters wide, and this many times that in the scene.
const WATER_SIZE: f32 = 10.0;
/// The same for a sea to fly over.
const SEA_SIZE: f32 = 110.0;
/// By the size of the water.
const LAKE_BED_SIZE: f32 = 24.0;
/// Hills far away, as the place and the size of a ball that is mostly below
/// the water.
const HILLS: [([f32; 3], [f32; 3]); 4] = [
    ([-52.0, -6.0, -70.0], [46.0, 20.0, 40.0]),
    ([36.0, -8.0, -80.0], [60.0, 26.0, 44.0]),
    ([84.0, -7.0, -22.0], [40.0, 18.0, 50.0]),
    ([-88.0, -7.0, -6.0], [44.0, 17.0, 56.0]),
];
/// The grass mesh is a square of this width with tufts in it.
const TUFTS_WIDTH: f32 = 6.0;

/// Sky, fog, soft shadows, shade in corners and a mild look with a little
/// glow. See "Looks" and "Shadows and corner shade" in the guide to landscapes.
/// `wide` is a world that one sees from high above.
fn environment_3d(wide: bool) -> String {
    let (fog, shadows, clouds) = match wide {
        true => (0.0011, 110, 0.52),
        false => (0.0025, 32, 0.46),
    };
    let sky = color([0.17, 0.47, 0.92]);
    let horizon = color([0.68, 0.85, 0.97]);
    format!(
        "(\n        sky: {sky},\n        horizon: {horizon},\n        skybox: (clouds: {clouds}),\n        ambient: 0.8,\n        \
         fog_density: {fog},\n        shadow_distance: {shadows},\n        shadow_resolution: 4096,\n        \
         shadow_softness: 1.5,\n        shadow_strength: 0.85,\n        ambient_occlusion: 0.7,\n        \
         look: (contrast: 1.08, saturation: 1.12, temperature: 0.1, bloom: 0.3, \
         bloom_threshold: 0.8, vignette: 0.15),\n    )"
    )
}

/// A 2D game has no sky or shadows, only the look of the finished picture.
fn environment_2d() -> String {
    // White light from everywhere, for models such as cars. Sprites need none.
    "(\n        sky: (0.13, 0.13, 0.14, 1),\n        horizon: (0.12, 0.12, 0.12, 1),\n        \
     ambient: 1,\n        \
     look: (contrast: 1.04, saturation: 1.1, bloom: 0.2, bloom_threshold: 0.85, \
     vignette: 0.22),\n    )"
        .into()
}

/// A sprite that only decorates, on a layer behind or in front of the game.
fn picture(name: &str, tone: [f32; 3], at: Vec3, size: [f32; 2]) -> Object {
    Object::new(name)
        .at(at)
        .scale(size[0], size[1], 1.0)
        .part("Sprite", sprite(tone))
}

impl Build<'_> {
    /// The mood of the scene, and a sun in 3D.
    pub fn light(&mut self) {
        if self.flat() {
            self.scene.environment = Some(environment_2d());
            return;
        }
        self.scene.environment = Some(environment_3d(self.wide()));
        let sun = Object::new("Sun")
            .at(Vec3::new(0.0, 8.0, 0.0))
            .rotation(Quat::from_xyzw(-0.42, 0.28, 0.14, 0.85).normalize())
            .part("DirectionalLight", "()");
        self.scene.add(sun);
    }

    /// Whether the world is so large that one flies through it.
    pub(super) fn wide(&self) -> bool {
        self.recipe.game == Game::Flying
    }

    /// Water all around a 3D world, with sand below it.
    pub fn water(&mut self) {
        // A scene without files of its own takes the water of the engine,
        // and has no sand to put below it.
        let material = if self.is_plain() { WATER } else { LAKE };
        if !self.is_plain() {
            self.file(LAKE, looks::lake_material());
        }
        let size = if self.wide() { SEA_SIZE } else { WATER_SIZE };
        let water = Object::new("Water")
            .at(Vec3::Y * WATER_LEVEL)
            .scale(size, 1.0, size)
            .part(
                "MeshRenderer",
                format!("(mesh: \"water plane\", material: {material:?})"),
            );
        self.decorate(water);
        if self.is_plain() {
            return;
        }
        let bed = Object::new("Lake bed").at(Vec3::Y * LAKE_BED).scale(
            size * LAKE_BED_SIZE,
            1.0,
            size * LAKE_BED_SIZE,
        );
        let bed = self.mesh(bed, "plane", Look::Sand);
        self.decorate(bed);
    }

    /// Hills at the horizon of a 3D world.
    pub fn hills(&mut self) {
        if self.flat() {
            return;
        }
        for (at, size) in HILLS {
            let hill = Object::new("Hill")
                .at(at.into())
                .scale(size[0], size[1], size[2]);
            let hill = self.mesh(hill, "sphere", Look::Hill);
            self.decorate(hill);
        }
    }

    /// A patch of grass in 3D, `width` by `depth` meters. It sways in the wind
    /// and nothing bumps into it.
    pub fn tufts(&mut self, at: Vec3, width: f32, depth: f32, turn: f32) {
        if self.flat() {
            return;
        }
        self.file(MEADOW, looks::meadow_material());
        let tufts = Object::new("Grass")
            .at(at)
            .rotation(Quat::from_rotation_y(turn.to_radians()))
            .scale(width / TUFTS_WIDTH, 1.0, depth / TUFTS_WIDTH)
            .part(
                "MeshRenderer",
                format!("(mesh: \"grass tufts\", material: {MEADOW:?})"),
            );
        self.decorate(tufts);
    }

    /// A bush in 3D. Nothing bumps into it.
    pub fn bush(&mut self, at: Vec3, size: f32) {
        if self.flat() {
            return;
        }
        // A few that differ, so that no row of them looks copied.
        let seed = (at.x * 7.0 + at.z * 13.0).abs() as u32 % 3 + 1;
        let bush = Object::new("Bush")
            .at(at)
            .scale(size, size, size)
            .part("Plant", format!("(kind: Bush, seed: {seed})"));
        self.decorate(bush);
    }

    /// Grass and bushes on the strip of ground around a 3D world seen from
    /// above, whose walls stand `width` and `height` apart.
    pub fn plants(&mut self, width: f32, height: f32) {
        if self.flat() {
            return;
        }
        // The middle of the strip.
        let (x, z) = ((width + MARGIN) * 0.5, (height + MARGIN) * 0.5);
        let patch = MARGIN - 0.6;
        for (at, turn) in [
            ([-x, -z], 0.0),
            ([x, -z], 90.0),
            ([x, z], 180.0),
            ([-x, z], 270.0),
            ([x * 0.15, -z], 45.0),
            ([-x, z * 0.1], 135.0),
        ] {
            self.tufts(Vec3::new(at[0], 0.0, at[1]), patch, patch, turn);
        }
        for (at, size) in [
            ([-x * 0.55, -z], 1.3),
            ([x * 0.62, -z], 1.0),
            ([x, -z * 0.35], 1.2),
            ([x, z * 0.5], 0.9),
            ([-x, -z * 0.5], 1.1),
            ([-x * 0.3, z], 1.0),
        ] {
            self.bush(Vec3::new(at[0], 0.0, at[1]), size);
        }
    }

    // ---------------------------------------------------------------------- 2D

    /// Behind a 2D world seen from the side: haze at the horizon, hills, and
    /// land below them. The sky is the color the camera clears with.
    pub(super) fn backdrop(&mut self) {
        /// Further away than anything of the game.
        const BEHIND: f32 = -8.0;
        /// Wider than any level.
        const WIDTH: f32 = 1600.0;
        /// Where the land ends and the sky begins.
        const HORIZON: f32 = -0.6;
        // Where each hill stands, how large it is, and whether it is near.
        const HILLS_2D: [(f32, f32, bool); 9] = [
            (-27.0, 6.0, false),
            (-19.0, 3.5, true),
            (-10.0, 7.5, false),
            (-3.0, 4.5, true),
            (6.0, 6.5, false),
            (14.0, 3.0, true),
            (22.0, 8.0, false),
            (31.0, 4.5, true),
            (40.0, 6.5, false),
        ];
        let haze = picture(
            "Haze",
            flat::HAZE,
            Vec3::new(0.0, HORIZON + 2.0, BEHIND),
            [WIDTH, 4.0],
        );
        self.decorate(haze);
        // A world to fly over is larger, and so are its hills.
        let (times, rounds) = if self.wide() { (3.0, 4) } else { (1.0, 1) };
        let all = (0..rounds).flat_map(|round| {
            let along = round as f32 * 67.0;
            HILLS_2D.map(|(x, size, near)| {
                (
                    (x + along - 20.0 * (times - 1.0)) * times,
                    size * times,
                    near,
                )
            })
        });
        for (x, size, near) in all {
            let (tone, layer) = match near {
                true => (flat::NEAR_HILL, BEHIND + 0.2),
                false => (flat::FAR_HILL, BEHIND + 0.1),
            };
            // A square on its corner, half of it below the horizon.
            let hill = picture("Hill", tone, Vec3::new(x, HORIZON, layer), [size, size])
                .rotation(Quat::from_rotation_z(FRAC_PI_4));
            self.decorate(hill);
        }
        let land = picture(
            "Land",
            flat::LAND,
            Vec3::new(0.0, HORIZON - 20.0, BEHIND + 0.3),
            [WIDTH, 40.0],
        );
        self.decorate(land);
    }

    /// The color behind everything in 2D.
    pub(super) fn sky_2d(&self) -> [f32; 3] {
        match self.plan() {
            Plan::Side => flat::SKY,
            Plan::Ground => flat::WATER,
        }
    }

    /// The ground of a 2D world seen from above: an island with a beach and
    /// lighter patches of grass.
    pub(super) fn island_2d(&mut self, width: f32, height: f32) {
        /// Below the marks on the ground, which are below what moves.
        const FLOOR: f32 = -1.0;
        const BEACH: f32 = 0.6;
        const SHALLOWS: f32 = 1.5;
        /// One tuft of lighter grass for this many squares of ground.
        const SPARSE: f32 = 14.0;
        const MOST_TUFTS: usize = 40;
        for (name, tone, more, layer) in [
            ("Shallows", flat::SHALLOWS, SHALLOWS, FLOOR - 0.2),
            ("Beach", Look::Sand.color(), BEACH, FLOOR - 0.1),
        ] {
            let around = picture(
                name,
                tone,
                Vec3::new(0.0, 0.0, layer),
                [width + more * 2.0, height + more * 2.0],
            );
            self.decorate(around);
        }
        let ground = picture(
            "Ground",
            Look::Ground.color(),
            Vec3::new(0.0, 0.0, FLOOR),
            [width, height],
        );
        self.scene.add(ground);
        // Tufts of lighter grass, spread evenly but not in rows.
        let count = ((width * height / SPARSE) as usize).min(MOST_TUFTS);
        for tuft in 0..count {
            // The golden angle never repeats a place.
            let (across, along) = (tuft as f32 * 0.618_034, tuft as f32 * 0.754_878);
            let at = Vec3::new(
                (across.fract() - 0.5) * (width - 1.0),
                (along.fract() - 0.5) * (height - 1.0),
                FLOOR + 0.05,
            );
            let size = 0.2 + 0.12 * (tuft % 3) as f32;
            let tuft = picture("Tuft", flat::TUFT, at, [size, size])
                .rotation(Quat::from_rotation_z(FRAC_PI_4));
            self.decorate(tuft);
        }
    }
}
