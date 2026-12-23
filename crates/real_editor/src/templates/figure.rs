//! Who the player is: a small figure and a kart. In 3D they are models, in 2D
//! they are put together from flat pictures.

use real_engine::prelude::*;

use super::build::{sprite, Build};
use super::looks::Look;
use super::scene::{color, Object};

/// Where the kart's wheels and its driver are, seen from the middle of the
/// kart's collider.
const KART_FLOOR: f32 = -0.4;
const DRIVER: Vec3 = Vec3::new(0.0, 0.22, 0.365);
const DRIVER_SIZE: f32 = 0.72;

const STATES: &str = "(
                    states: [
                        (name: \"Idle\"),
                        (name: \"Move\", clips: [(clip: \"Walk\", at: 1.5), (clip: \"Run\", at: 6)], speed: 1.3),
                        (name: \"Jump\", looping: false),
                    ],
                    transitions: [
                        (from: \"\", to: \"Jump\", when: [(value: \"grounded\", is: Below(0.5))], fade: 0.1),
                        (from: \"Jump\", to: \"Move\", when: [(value: \"grounded\", is: Above(0.5)), (value: \"speed\", is: Above(0.3))], fade: 0.1),
                        (from: \"Jump\", to: \"Idle\", when: [(value: \"grounded\", is: Above(0.5))], fade: 0.15),
                        (from: \"Idle\", to: \"Move\", when: [(value: \"speed\", is: Above(0.3))], fade: 0.15),
                        (from: \"Move\", to: \"Idle\", when: [(value: \"speed\", is: Below(0.3))], fade: 0.2),
                    ],
                )";

/// The player from the front as flat pictures, as parts of the body's sprite:
/// name, look, middle and size.
const FLAT_FIGURE: [(&str, Look, [f32; 2], [f32; 2]); 6] = [
    ("Head", Look::Skin, [0.0, 0.2], [0.84, 0.4]),
    ("Cap", Look::Accent, [0.0, 0.42], [1.0, 0.16]),
    ("Eye", Look::Dark, [-0.2, 0.2], [0.13, 0.13]),
    ("Eye", Look::Dark, [0.2, 0.2], [0.13, 0.13]),
    ("Belt", Look::Trousers, [0.0, -0.22], [1.0, 0.08]),
    ("Legs", Look::Trousers, [0.0, -0.42], [0.8, 0.16]),
];

/// A kart seen from above as flat pictures, in meters around its middle:
/// name, look, middle and size. It drives towards positive Y.
const FLAT_KART: [(&str, Look, [f32; 2], [f32; 2]); 8] = [
    ("Tire", Look::Dark, [-0.38, 0.32], [0.16, 0.3]),
    ("Tire", Look::Dark, [0.38, 0.32], [0.16, 0.3]),
    ("Tire", Look::Dark, [-0.38, -0.32], [0.16, 0.3]),
    ("Tire", Look::Dark, [0.38, -0.32], [0.16, 0.3]),
    ("Nose", Look::Accent, [0.0, 0.47], [0.5, 0.16]),
    ("Stripe", Look::White, [0.0, 0.2], [0.14, 0.4]),
    ("Helmet", Look::Accent, [0.0, -0.12], [0.34, 0.34]),
    ("Wing", Look::Accent, [0.0, -0.5], [0.8, 0.14]),
];

impl Build<'_> {
    /// The body of a player in 3D, `size` times two meters tall. It is its
    /// own object, so that it can turn and hide without the player's place
    /// changing, and the first one inside the player, where scripts look for
    /// it.
    pub(super) fn figure(&mut self, player: usize, size: f32, walks: bool) {
        let ahead = Quat::from_rotation_y(self.heading().to_radians());
        let body = Object::new("Body")
            .rotation(ahead)
            .scale(size, size, size)
            .inside(player);
        let body = self.scene.add(body);
        // It stands, walks, runs and jumps by how fast the player moves. One
        // that goes from square to square has no speed.
        let states = if walks {
            STATES
        } else {
            "(states: [(name: \"Idle\")])"
        };
        let model = Object::new("Figure")
            .with_model("models/figure.glb")
            .part("AnimationStates", states);
        self.scene.add(model.inside(body));
    }

    /// The body of a 2D player, whose own sprite is the shirt.
    pub(super) fn flat_figure(&mut self, player: usize) {
        for (name, look, at, size) in FLAT_FIGURE {
            let part = Object::new(name)
                .at(Vec3::new(at[0], at[1], 0.02))
                .scale(size[0], size[1], 1.0)
                .part("Sprite", sprite(look.color()));
            self.scene.add(part.inside(player));
        }
    }

    /// A kart around the middle of its collider, with someone at the wheel. It
    /// drives towards negative Z.
    pub(super) fn kart_parts(&mut self, kart: usize) {
        let model = Object::new("Kart")
            .at(Vec3::Y * KART_FLOOR)
            .with_model("models/kart.glb");
        self.scene.add(model.inside(kart));
        let driver = Object::new("Driver")
            .at(DRIVER)
            .scale(DRIVER_SIZE, DRIVER_SIZE, DRIVER_SIZE)
            .with_model("models/figure.glb")
            .part("AnimationStates", "(states: [(name: \"Sit\")])");
        self.scene.add(driver.inside(kart));
    }

    pub(super) fn flat_kart_parts(&mut self, kart: usize) {
        for (index, (name, look, at, size)) in FLAT_KART.into_iter().enumerate() {
            // Tires below the kart, everything else on top of it.
            let layer = if name == "Tire" { -0.05 } else { 0.05 };
            let part = Object::new(name)
                .at(Vec3::new(at[0], at[1], layer + index as f32 * 0.001))
                .part(
                    "Sprite",
                    format!(
                        "(size: ({}, {}), color: {})",
                        size[0],
                        size[1],
                        color(look.color())
                    ),
                );
            self.scene.add(part.inside(kart));
        }
    }
}
