//! What is around a level and gives it a mood: sky, fog and shadows, water in
//! 3D. What stands in 3D worlds is in `things.rs`, and 2D worlds are in `flat.rs`.

use real_engine::prelude::*;

use super::build::Build;
use super::land::WATER_LEVEL;
use super::looks::{Look, LAKE, WATER};
use super::options::Game;
use super::scene::Object;

/// Where the water around a scene without files of its own lies. Its ground is one
/// meter thick, so its sides show above the water.
const PLAIN_WATER: f32 = -0.7;
const LAKE_BED: f32 = -4.0;
/// The water mesh is 20 meters wide, and this many times that in the scene.
const WATER_SIZE: f32 = 10.0;
/// The same for a sea to fly over.
const SEA_SIZE: f32 = 110.0;
/// By the size of the water.
const LAKE_BED_SIZE: f32 = 24.0;
/// A 2D game has no sky or shadows, only the look of the finished picture.
fn environment_2d() -> String {
    // White light from everywhere, for models such as cars. Sprites need none.
    "(\n        sky: (0.13, 0.13, 0.14, 1),\n        horizon: (0.12, 0.12, 0.12, 1),\n        \
     ambient: 1,\n        \
     look: (contrast: 1.04, saturation: 1.1, bloom: 0.2, bloom_threshold: 0.85, \
     vignette: 0.22),\n    )"
        .into()
}

impl Build<'_> {
    /// The mood of the scene, and a sun in 3D.
    pub fn light(&mut self) {
        if self.flat() {
            self.scene.environment = Some(environment_2d());
            return;
        }
        let theme = self.theme();
        self.scene.environment = Some(theme.environment(self.wide()));
        let (turn, shines) = theme.sun();
        let sun = Object::new("Sun")
            .at(Vec3::new(0.0, 8.0, 0.0))
            .rotation(turn)
            .part("DirectionalLight", shines);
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
        let (material, level) = match self.is_plain() {
            true => (WATER, PLAIN_WATER),
            false => (LAKE, WATER_LEVEL),
        };
        if !self.is_plain() {
            self.file(LAKE, self.theme().lake());
        }
        let size = if self.wide() { SEA_SIZE } else { WATER_SIZE };
        let water = Object::new("Water")
            .at(Vec3::Y * level)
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
}
