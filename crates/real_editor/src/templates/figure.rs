//! Who the player is: a small figure and a kart, put together from the
//! shapes that come with the engine.

use std::f32::consts::FRAC_PI_2;

use real_engine::prelude::*;

use super::build::{sprite, Build};
use super::looks::Look;
use super::scene::{color, Object};

/// One part of something made of shapes: name, mesh, look, where its middle
/// is and how large it is.
type Part = (&'static str, &'static str, Look, [f32; 3], [f32; 3]);

/// A figure of two meters, around its middle. It looks towards negative Z,
/// and carries a pack, so that it also shows from behind which way it looks.
const FIGURE: [Part; 11] = [
    (
        "Torso",
        "capsule",
        Look::Player,
        [0.0, -0.1, 0.0],
        [0.62, 0.36, 0.5],
    ),
    (
        "Head",
        "sphere",
        Look::Skin,
        [0.0, 0.5, 0.0],
        [0.62, 0.6, 0.62],
    ),
    (
        "Cap",
        "sphere",
        Look::Accent,
        [0.0, 0.72, 0.02],
        [0.68, 0.36, 0.68],
    ),
    (
        "Brim",
        "cube",
        Look::Accent,
        [0.0, 0.62, -0.36],
        [0.46, 0.06, 0.3],
    ),
    (
        "Eye",
        "sphere",
        Look::Dark,
        [-0.13, 0.48, -0.28],
        [0.09, 0.12, 0.06],
    ),
    (
        "Eye",
        "sphere",
        Look::Dark,
        [0.13, 0.48, -0.28],
        [0.09, 0.12, 0.06],
    ),
    (
        "Arm",
        "capsule",
        Look::Player,
        [-0.4, -0.08, 0.0],
        [0.2, 0.27, 0.2],
    ),
    (
        "Arm",
        "capsule",
        Look::Player,
        [0.4, -0.08, 0.0],
        [0.2, 0.27, 0.2],
    ),
    (
        "Leg",
        "cylinder",
        Look::Trousers,
        [-0.16, -0.72, 0.0],
        [0.26, 0.56, 0.26],
    ),
    (
        "Leg",
        "cylinder",
        Look::Trousers,
        [0.16, -0.72, 0.0],
        [0.26, 0.56, 0.26],
    ),
    (
        "Pack",
        "cube",
        Look::Crate,
        [0.0, -0.06, 0.32],
        [0.4, 0.44, 0.22],
    ),
];

/// The same from the front as flat pictures, as parts of the body's sprite:
/// name, look, middle and size.
const FLAT_FIGURE: [(&str, Look, [f32; 2], [f32; 2]); 6] = [
    ("Head", Look::Skin, [0.0, 0.2], [0.84, 0.4]),
    ("Cap", Look::Accent, [0.0, 0.42], [1.0, 0.16]),
    ("Eye", Look::Dark, [-0.2, 0.2], [0.13, 0.13]),
    ("Eye", Look::Dark, [0.2, 0.2], [0.13, 0.13]),
    ("Belt", Look::Trousers, [0.0, -0.22], [1.0, 0.08]),
    ("Legs", Look::Trousers, [0.0, -0.42], [0.8, 0.16]),
];

/// A kart around the middle of its collider. It drives towards negative Z.
const KART: [Part; 8] = [
    (
        "Chassis",
        "cube",
        Look::Player,
        [0.0, 0.0, 0.0],
        [1.2, 0.4, 2.0],
    ),
    (
        "Stripe",
        "cube",
        Look::White,
        [0.0, 0.2, -0.3],
        [0.3, 0.03, 1.4],
    ),
    (
        "Nose",
        "cube",
        Look::Accent,
        [0.0, -0.03, -1.05],
        [0.9, 0.3, 0.2],
    ),
    (
        "Seat",
        "cube",
        Look::Dark,
        [0.0, 0.4, 0.72],
        [0.8, 0.5, 0.16],
    ),
    (
        "Driver",
        "capsule",
        Look::Player,
        [0.0, 0.4, 0.4],
        [0.5, 0.22, 0.42],
    ),
    (
        "Helmet",
        "sphere",
        Look::Accent,
        [0.0, 0.76, 0.4],
        [0.46, 0.46, 0.46],
    ),
    (
        "Visor",
        "cube",
        Look::Dark,
        [0.0, 0.76, 0.2],
        [0.34, 0.14, 0.1],
    ),
    (
        "Wing",
        "cube",
        Look::Accent,
        [0.0, 0.5, 1.02],
        [1.3, 0.06, 0.34],
    ),
];
const TIRES: [[f32; 2]; 4] = [[-0.7, -0.65], [0.7, -0.65], [-0.7, 0.65], [0.7, 0.65]];
const TIRE: [f32; 3] = [0.6, 0.3, 0.6];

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
    fn parts(&mut self, parent: usize, parts: &[Part]) {
        for (name, mesh, look, at, size) in parts {
            let part = Object::new(name)
                .at((*at).into())
                .scale(size[0], size[1], size[2]);
            let part = self.mesh(part, mesh, *look);
            self.scene.add(part.inside(parent));
        }
    }

    /// The body of a player in 3D, `size` times two meters tall. It is its
    /// own object, so that it can turn and hide without the player's place
    /// changing, and the first one inside the player, where scripts look for
    /// it.
    pub(super) fn figure(&mut self, player: usize, size: f32) {
        let ahead = Quat::from_rotation_y(self.heading().to_radians());
        let body = Object::new("Body")
            .rotation(ahead)
            .scale(size, size, size)
            .inside(player);
        let body = self.scene.add(body);
        self.parts(body, &FIGURE);
    }

    /// The same for a 2D player, whose own sprite is the shirt.
    pub(super) fn flat_figure(&mut self, player: usize) {
        for (name, look, at, size) in FLAT_FIGURE {
            let part = Object::new(name)
                .at(Vec3::new(at[0], at[1], 0.02))
                .scale(size[0], size[1], 1.0)
                .part("Sprite", sprite(look.color()));
            self.scene.add(part.inside(player));
        }
    }

    pub(super) fn kart_parts(&mut self, kart: usize) {
        self.parts(kart, &KART);
        for [x, z] in TIRES {
            // Tires lie on their side.
            let tire = Object::new("Tire")
                .at(Vec3::new(x, -0.05, z))
                .rotation(Quat::from_rotation_z(FRAC_PI_2))
                .scale(TIRE[0], TIRE[1], TIRE[2]);
            let tire = self.mesh(tire, "cylinder", Look::Dark);
            self.scene.add(tire.inside(kart));
        }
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
