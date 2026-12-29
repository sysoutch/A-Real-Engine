//! A room that looks like a photo: baked bounced light, materials with normal maps, soft
//! shadows and dust in the sun. It is the one of the demo Quiet room, with a player to walk
//! through it. Its models and images are downloaded, see `starters.rs`.

use real_engine::prelude::*;

use crate::templates::build::{Build, Button, FOUR_WAY};
use crate::templates::scene::Object;

const SCENE: &str = include_str!("../../../../../games/quiet_room/scenes/main.scene.ron");
/// The demo has its own way to look around, so everything from here on is left out.
const PLAYER: &str = "        (\n            name: Some(\"Player\")";

/// The middle of the player, who starts in the corner across from the window.
const AT: Vec3 = Vec3::new(2.0, 0.95, 1.75);
const EYES: f32 = 0.62;
/// Degrees to the left, towards the sofa.
const TURN: f32 = 44.0;
/// Someone at home, in meters per second. A jump stays below the ceiling.
const SPEED: f32 = 2.0;
const JUMP: f32 = 2.6;

pub fn build(build: &mut Build) {
    let end = SCENE.find(PLAYER).expect("the demo has a player");
    build.scene.start = Some(&SCENE[..end]);

    let player = Object::new("Player")
        .at(AT)
        .part("Collider", "(shape: Capsule(radius: 0.25, height: 1.7))")
        .part("CharacterController", "()")
        .script("walk", &[("speed", SPEED.into()), ("jump", JUMP.into())]);
    let player = build.scene.add(player);
    // What turns with the player. A figure would go in here.
    build.scene.add(Object::new("Body").inside(player));

    let eyes = AT + Vec3::Y * EYES;
    let ahead = Quat::from_rotation_y(TURN.to_radians()) * Vec3::NEG_Z;
    let camera = Object::new("Camera")
        .at(eyes)
        .looking_at(eyes + ahead)
        .part(
            "Camera",
            "(projection: Perspective(fov_y: 0.95, near: 0.05, far: 200))",
        )
        .part("AudioListener", "(ignore_z: false, pan_strength: 0.8)")
        .script(
            "first_person",
            &[("eye_height", EYES.into()), ("turn", TURN.into())],
        );
    build.scene.add(camera);

    build.help("Look", "Mouse (click to catch it, Escape lets go)");
    build.help("Move", "WASD or arrows");
    build.help("Jump", "Space");
    let mut buttons: Vec<Button> = FOUR_WAY.into();
    buttons.push(Button::Jump);
    build.touch(&buttons);
}
