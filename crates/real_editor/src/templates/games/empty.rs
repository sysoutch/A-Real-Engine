//! A camera, a light, ground and a few things that fall. No scripts.

use real_engine::prelude::*;

use crate::templates::build::{Build, Plan};
use crate::templates::looks::Look;
use crate::templates::scene::{color, Object};

const BALL: &str = "(shape: Sphere(radius: 0.5))";
const GROUND: f32 = 20.0;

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
        build.solid("Ground", Look::Ground, [0.0, -3.0], [14.0, 1.0], 0.0);
        for at in [[0.0, 2.0], [0.6, 3.5]] {
            let fallen = build.solid("Box", Look::Crate, at, [1.0, 1.0], 0.0);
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
    for place in [Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.3, 2.5, 0.0)] {
        let mut fallen = Object::new("Box")
            .at(place)
            .part("Collider", "()")
            .part("RigidBody", "()");
        // Without files, a scene has only what comes with the engine.
        if build.plain {
            fallen = build.mesh(fallen, "cube", Look::Crate);
            build.scene.add(fallen);
        } else {
            let fallen = build.scene.add(fallen);
            build.crate_model(fallen);
        }
    }
    let ball = Object::new("Ball").at(Vec3::new(-1.5, 4.0, 0.0));
    let ball = build
        .mesh(ball, "sphere", Look::Target)
        .part("Collider", BALL)
        .part("RigidBody", "()");
    build.scene.add(ball);
}
