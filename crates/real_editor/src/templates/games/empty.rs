//! A camera, a light, ground and a few things that fall. No scripts.

use real_engine::prelude::*;

use crate::templates::build::{Build, Plan};
use crate::templates::flat::{box_of, paint, Patch};
use crate::templates::land::{inside, shore, usual, Land};
use crate::templates::looks::Look;
use crate::templates::scene::{color, Object};
use crate::tiles::{first_map, MEADOW};

const BALL: &str = "(shape: Sphere(radius: 0.5))";
const GROUND: f32 = 20.0;

/// A small island.
pub const LAND: Land = Land {
    file: "terrain/island.terrain",
    middle: [0.0, 0.0],
    blocks: [3, 3],
    cell: 0.5,
    height: |at| shore(inside(at, [0.0, 0.0], [15.0, 14.0], 8.0)),
    paint: usual,
};

/// Its top is two meters below the middle.
const GROUND_2D: &[Patch] = &[
    ("Ground", "grass", [-7, -5], [6, -3]),
    ("Ground", "stone", [-4, -5], [2, -5]),
    ("Behind", "flower", [3, -2], [3, -2]),
    ("Behind", "rock", [-7, -2], [-7, -2]),
    ("In front", "tuft", [-5, -2], [-4, -2]),
    ("In front", "tuft", [4, -2], [4, -2]),
];

pub fn build(build: &mut Build) {
    if build.flat() {
        build.lay_out(Plan::Side);
        let sky = color(build.sky_2d());
        build.scene.add(
            Object::new("Camera")
                .part(
                    "Camera",
                    format!(
                        "(projection: Orthographic(height: 10.0), sky: false, clear: Some({sky}))"
                    ),
                )
                .part("AudioListener", "(ignore_z: true, pan_strength: 0.8)"),
        );
        if !build.is_plain() {
            let mut map = first_map(MEADOW);
            paint(&mut map, GROUND_2D);
            build.level(&map, Vec2::ZERO);
            build.all_stand_2d("tree", &[[-5.2, -2.0, 0.9]]);
            build.all_stand_2d("fir", &[[5.4, -2.0, 0.8]]);
            build.all_stand_2d("bush", &[[-2.8, -2.0, 0.8]]);
        } else {
            build.solid("Ground", Look::Ground, [0.0, -3.0], [14.0, 1.0], 0.0);
        }
        for at in [[0.0, 2.0], [0.6, 3.5]] {
            let fallen = match build.is_plain() {
                true => build.solid("Box", Look::Crate, at, [1.0, 1.0], 0.0),
                false => {
                    let fallen = Object::new("Box")
                        .at(build.spot(at))
                        .pictured("brick", 1.0)
                        .part("Dimension", "D2")
                        .part("Collider", box_of([1.0; 2], Vec2::ZERO));
                    build.scene.add(fallen)
                }
            };
            build.scene.get(fallen).add_part("RigidBody", "()");
        }
        return;
    }
    build.lay_out(Plan::Ground);
    build.scene.add(
        Object::new("Camera")
            .at(Vec3::new(5.0, 4.0, 9.0))
            .looking_at(Vec3::Y)
            .part("Camera", "()")
            .part("AudioListener", "(ignore_z: false, pan_strength: 0.8)"),
    );
    build.floor(GROUND, GROUND);
    if !build.is_plain() {
        build.trees(&[[-5.0, -5.0, 5.4], [6.4, -6.6, 4.8]]);
        build.bushes(&[[-2.4, -6.0, 0.9]]);
        build.rocks(&[[3.6, -4.4, 1.3]]);
    }
    for place in [Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.3, 2.5, 0.0)] {
        let fallen = Object::new("Box")
            .at(place)
            .part("Collider", "()")
            .part("RigidBody", "()");
        let fallen = build.scene.add(fallen);
        build.crate_model(fallen);
    }
    let ball = Object::new("Ball").at(Vec3::new(-1.5, 4.0, 0.0));
    let ball = build
        .mesh(ball, "sphere", Look::Target)
        .part("Collider", BALL)
        .part("RigidBody", "()");
    build.scene.add(ball);
}
