//! Who the player is: a small figure and a kart. In 3D they are models, in 2D
//! they are put together from flat pictures.

use std::f32::consts::PI;

use real_engine::prelude::*;

use super::build::{sprite, Build};
use super::looks::Look;
use super::scene::{color, Object};

/// The road lies this high on the ground that the kart's collider stands on.
const ROAD: f32 = 0.05;
/// Everything about the kart is measured from the road below its middle, which
/// is here, seen from the middle of its collider.
const KART_FLOOR: f32 = ROAD - KART_SIZE.y * 0.5;
/// The box that the kart bumps into things with.
pub(super) const KART_SIZE: Vec3 = Vec3::new(1.5, 0.7, 2.2);
/// The model of a wheel is this tall and turns around its middle.
const WHEEL_SIZE: f32 = 0.54;
/// Name, how far to the side and to the front, and how large.
const WHEELS: [(&str, f32, f32, f32); 4] = [
    ("Front wheel left", -0.62, -0.553, 1.0),
    ("Front wheel right", 0.62, -0.553, 1.0),
    ("Back wheel left", -0.63, 0.587, 1.12),
    ("Back wheel right", 0.63, 0.587, 1.12),
];
/// Parts of the kart that do not move: name, model and place.
const KART_PARTS: [(&str, &str, Vec3); 4] = [
    ("Bodywork", "models/kart_body.glb", Vec3::ZERO),
    ("Seat", "models/kart_seat.glb", Vec3::new(0.0, 0.25, 0.33)),
    (
        "Engine",
        "models/kart_engine.glb",
        Vec3::new(0.0, 0.44, 0.8),
    ),
    (
        "Spoiler",
        "models/kart_spoiler.glb",
        Vec3::new(0.0, 0.5, 0.98),
    ),
];
const STEERING_WHEEL: Vec3 = Vec3::new(0.0, 0.63, -0.1);
/// How far it leans towards the driver, in degrees.
const STEERING_TILT: f32 = -36.0;
const DRIVER: Vec3 = Vec3::new(0.0, 0.64, 0.3);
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
/// name, look, middle and size. It drives towards positive Y. Wheels are below
/// the body, which is the kart's own sprite, and everything else is on top.
const FLAT_KART: [(&str, Look, [f32; 2], [f32; 2]); 18] = [
    ("Axle", Look::Stone, [0.0, 0.28], [0.6, 0.05]),
    ("Axle", Look::Stone, [0.0, -0.29], [0.6, 0.05]),
    ("Front wheel left", Look::Dark, [-0.33, 0.28], [0.14, 0.27]),
    ("Front wheel right", Look::Dark, [0.33, 0.28], [0.14, 0.27]),
    ("Back wheel left", Look::Dark, [-0.34, -0.29], [0.16, 0.3]),
    ("Back wheel right", Look::Dark, [0.34, -0.29], [0.16, 0.3]),
    ("Nose", Look::Dark, [0.0, 0.52], [0.34, 0.06]),
    ("Line", Look::Accent, [-0.215, 0.12], [0.03, 0.7]),
    ("Line", Look::Accent, [0.215, 0.12], [0.03, 0.7]),
    ("Stripe", Look::White, [0.0, 0.32], [0.11, 0.34]),
    ("Seat", Look::Dark, [0.0, -0.08], [0.32, 0.42]),
    ("Steering wheel", Look::Stone, [0.0, 0.08], [0.2, 0.04]),
    ("Engine", Look::Stone, [0.0, -0.36], [0.2, 0.12]),
    ("Wing", Look::Accent, [0.0, -0.49], [0.6, 0.14]),
    ("Wing tip", Look::Player, [-0.32, -0.49], [0.05, 0.19]),
    ("Wing tip", Look::Player, [0.32, -0.49], [0.05, 0.19]),
    ("Cap", Look::Accent, [0.0, -0.13], [0.24, 0.24]),
    ("Brim", Look::Accent, [0.0, 0.01], [0.18, 0.05]),
];
const FLAT_KART_BELOW: usize = 6;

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
    /// drives towards negative Z. `kart.lua` finds what turns by its name.
    pub(super) fn kart_parts(&mut self, kart: usize) {
        let model = Object::new("Kart").at(Vec3::Y * KART_FLOOR).inside(kart);
        let model = self.scene.add(model);
        for (name, file, place) in KART_PARTS {
            let part = Object::new(name).at(place).with_model(file);
            self.scene.add(part.inside(model));
        }
        for (name, side, ahead, size) in WHEELS {
            // The outside of the model looks to the right.
            let turn = if side < 0.0 { PI } else { 0.0 };
            let wheel = Object::new(name)
                .at(Vec3::new(side, WHEEL_SIZE * 0.5 * size, ahead))
                .rotation(Quat::from_rotation_y(turn))
                .scale(size, size, size)
                .with_model("models/kart_wheel.glb");
            self.scene.add(wheel.inside(model));
        }
        let steering = Object::new("Steering wheel")
            .at(STEERING_WHEEL)
            .rotation(Quat::from_rotation_x(STEERING_TILT.to_radians()))
            .with_model("models/kart_steering_wheel.glb");
        self.scene.add(steering.inside(model));
        let driver = Object::new("Driver")
            .at(DRIVER)
            .scale(DRIVER_SIZE, DRIVER_SIZE, DRIVER_SIZE)
            .with_model("models/figure.glb")
            .part("AnimationStates", "(states: [(name: \"Sit\")])");
        self.scene.add(driver.inside(model));
    }

    pub(super) fn flat_kart_parts(&mut self, kart: usize) {
        for (index, (name, look, at, size)) in FLAT_KART.into_iter().enumerate() {
            let layer = if index < FLAT_KART_BELOW { -0.05 } else { 0.05 };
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
