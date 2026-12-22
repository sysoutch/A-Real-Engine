//! A camera, a light and a few things that fall. No scripts.

use real_engine::prelude::*;

use crate::templates::build::Build;
use crate::templates::scene::Object;

const BALL: &str = "(shape: Sphere(radius: 0.5))";

pub fn build(build: &mut Build) {
    let mut add = |object: Object| build.scene.add(object);
    if build.recipe.two_d() {
        let solid = |name: &str| {
            Object::new(name)
                .part("Sprite", "()")
                .part("Dimension", "D2")
                .part("Collider", "()")
        };
        add(Object::new("Camera")
            .part(
                "Camera",
                "(projection: Orthographic(height: 10.0), sky: false, clear: Some((0.05, 0.1, 0.18, 1.0)))",
            )
            .part("AudioListener", "(ignore_z: true, pan_strength: 0.8)"));
        add(solid("Ground")
            .at(Vec3::new(0.0, -3.0, 0.0))
            .scale(14.0, 1.0, 1.0));
        add(solid("Box")
            .at(Vec3::new(0.0, 2.0, 0.0))
            .part("RigidBody", "()"));
        add(solid("Box")
            .at(Vec3::new(0.6, 3.5, 0.0))
            .part("RigidBody", "()"));
        return;
    }
    let shape = |name: &str, mesh: &str| {
        Object::new(name).part("MeshRenderer", format!("(mesh: {mesh:?})"))
    };
    add(Object::new("Camera")
        .at(Vec3::new(5.0, 4.0, 9.0))
        .looking_at(Vec3::Y)
        .part("Camera", "()")
        .part("AudioListener", "(ignore_z: false, pan_strength: 0.8)"));
    add(Object::new("Sun")
        .at(Vec3::new(0.0, 8.0, 0.0))
        .rotation(Quat::from_xyzw(-0.42, 0.28, 0.14, 0.85).normalize())
        .part("DirectionalLight", "()"));
    add(shape("Ground", "cube")
        .at(Vec3::new(0.0, -0.5, 0.0))
        .scale(20.0, 1.0, 20.0)
        .part("Collider", "()"));
    for place in [Vec3::new(0.0, 0.5, 0.0), Vec3::new(0.3, 2.5, 0.0)] {
        add(shape("Box", "cube")
            .at(place)
            .part("Collider", "()")
            .part("RigidBody", "()"));
    }
    add(shape("Ball", "sphere")
        .at(Vec3::new(-1.5, 4.0, 0.0))
        .part("Collider", BALL)
        .part("RigidBody", "()"));
}
