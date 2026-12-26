//! Who the player is: a small figure, which is made from numbers in 3D and flat pictures in
//! 2D, and a car that the engine builds.

use std::f32::consts::FRAC_PI_2;

use real_engine::glam::EulerRot;
use real_engine::prelude::*;

use super::build::{sprite, Build};
use super::looks::Look;
use super::scene::Object;

/// The box that the car bumps into things with, without its wheels, and how high
/// its middle is. `garage.lua` makes it as long and wide as the chosen car.
pub(super) const CAR_SIZE: Vec3 = Vec3::new(1.35, 0.5, 2.0);
pub(super) const CAR_MIDDLE: f32 = 0.5;
/// How large cars are in 2D, where the track is smaller too.
pub(super) const CAR_SCALE_2D: f32 = 0.5;
/// Where someone sits in a kart, seen from the road below its middle.
const DRIVER: Vec3 = Vec3::new(0.0, 0.52, 0.14);
const DRIVER_SIZE: f32 = 0.66;

/// Hands on the rim of the steering wheel, which turns them along.
const HANDS_ON_WHEEL: &str = "(
                    feet: false,
                    reach: [
                        (part: \"Hand left\", to: \"Steering wheel\", at: (-0.13, 0.03, 0.02)),
                        (part: \"Hand right\", to: \"Steering wheel\", at: (0.13, 0.03, 0.02)),
                    ],
                )";

const STATES: &str = "(
                    states: [
                        (name: \"Idle\"),
                        (name: \"Move\", clips: [(clip: \"Walk\", at: 1.5), (clip: \"Run\", at: 6)], speed: 1.3),
                        (name: \"Jump\", looping: false),
                        (name: \"Swim\"), (name: \"Float\"), (name: \"Climb\"), (name: \"Ride\"),
                    ],
                    transitions: [
                        (from: \"\", to: \"Ride\", when: [(value: \"riding\", is: Above(0.5))], fade: 0.25),
                        (from: \"\", to: \"Climb\", when: [(value: \"climbing\", is: Above(0.5))], fade: 0.15),
                        (from: \"\", to: \"Swim\", when: [(value: \"swimming\", is: Above(0.5)), (value: \"speed\", is: Above(0.4))], fade: 0.4),
                        (from: \"\", to: \"Float\", when: [(value: \"swimming\", is: Above(0.5)), (value: \"speed\", is: Below(0.4))], fade: 0.5),
                        (from: \"\", to: \"Jump\", when: [(value: \"grounded\", is: Below(0.5)), (value: \"swimming\", is: Below(0.5)), (value: \"climbing\", is: Below(0.5)), (value: \"riding\", is: Below(0.5))], fade: 0.1),
                        (from: \"Ride\", to: \"Idle\", when: [(value: \"riding\", is: Below(0.5))], fade: 0.25),
                        (from: \"Climb\", to: \"Idle\", when: [(value: \"climbing\", is: Below(0.5))], fade: 0.15),
                        (from: \"Swim\", to: \"Move\", when: [(value: \"swimming\", is: Below(0.5))], fade: 0.3),
                        (from: \"Float\", to: \"Idle\", when: [(value: \"swimming\", is: Below(0.5))], fade: 0.3),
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
    ("Hair", Look::Band, [0.0, 0.42], [0.92, 0.18]),
    ("Eye", Look::Dark, [-0.2, 0.2], [0.13, 0.13]),
    ("Eye", Look::Dark, [0.2, 0.2], [0.13, 0.13]),
    ("Belt", Look::Trousers, [0.0, -0.22], [1.0, 0.08]),
    ("Legs", Look::Trousers, [0.0, -0.42], [0.8, 0.16]),
];

/// Someone two meters tall, made from numbers. In the Inspector they get other
/// clothes and hair.
fn person(name: &'static str) -> Object {
    Object::new(name)
        .part("Figure", "(height: 2.0)")
        .part("AnimationPlayer", "(model: \"Person\")")
}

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
        // Its feet are a meter below the middle of the player.
        let mut model = person("Figure")
            .at(Vec3::NEG_Y)
            .part("AnimationStates", states);
        if walks {
            // Feet stand on steps and slopes, and hands hold on.
            model = model.part("Limbs", "()");
        }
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

    /// A car around the middle of its collider, with someone at the wheel. It
    /// drives towards negative Z, or in 2D towards positive Y.
    pub(super) fn car_parts(&mut self, player: usize) {
        let car = Object::new("Car").part("Car", "(kind: Kart, solid: false)");
        // Seen from straight above, its roof looks at the camera.
        let car = match self.flat() {
            true => car.rotation(Quat::from_rotation_x(FRAC_PI_2)).scale(
                CAR_SCALE_2D,
                CAR_SCALE_2D,
                CAR_SCALE_2D,
            ),
            false => car.at(Vec3::NEG_Y * CAR_MIDDLE),
        };
        if self.flat() {
            // Sprites need no light, but a car does.
            let sun = Object::new("Sun")
                .rotation(Quat::from_euler(EulerRot::XYZ, -0.9, -0.7, 0.0))
                .part("DirectionalLight", "()");
            self.scene.add(sun);
        }
        let car = self.scene.add(car.inside(player));
        let driver = person("Driver")
            .at(DRIVER + Vec3::NEG_Y * DRIVER_SIZE)
            .scale(DRIVER_SIZE, DRIVER_SIZE, DRIVER_SIZE)
            .part("AnimationStates", "(states: [(name: \"Sit\")])")
            .part("Limbs", HANDS_ON_WHEEL);
        self.scene.add(driver.inside(car));
    }
}
