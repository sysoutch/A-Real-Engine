//! Plays the systems of the library in a new project, as a user gets them.

use std::path::Path;

use super::Robot;
use crate::camera::Ray;
use crate::library::Place;
use crate::templates::{Angle, Camera, Game, Kind as Dimension, Recipe};
use real_engine::prelude::*;

const DESKTOP: (u32, u32) = (1280, 720);
const PHONES: [(u32, u32); 2] = [(1688, 780), (780, 1688)];
const WAYS: [(KeyCode, &str); 4] = [
    (KeyCode::Digit1, "beam"),
    (KeyCode::Digit2, "laser"),
    (KeyCode::Digit3, "plasma"),
    (KeyCode::Digit4, "thermite"),
];

/// Takes the Melt Gun from its stand and fires it in every way and view.
pub fn tour(robot: &mut Robot, shop: &Path, folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let mut behind = Recipe::new("Seen from behind", Dimension::ThreeD, Game::Platformer);
    behind.camera = Some(Camera::Both);
    behind.angle = Some(Angle::Free);
    let mut above = Recipe::new("Seen from above", Dimension::ThreeD, Game::Adventure);
    above.camera = Some(Camera::Both);
    for (recipe, view) in [(behind, "behind"), (above, "above")] {
        play(robot, &recipe, view, shop, folder)?;
    }
    Ok(())
}

/// Makes a project and puts an entry on the ground, so many meters in front of its player. Gives
/// the place, and where the keys lead: away from the camera.
pub(super) fn put(
    robot: &mut Robot,
    recipe: &Recipe,
    (entry, meters): (&str, f32),
    shop: &Path,
    folder: &Path,
) -> Result<(Vec3, Vec3), String> {
    robot.make(folder, recipe)?;
    robot.workspace().library.read_from(shop.into());
    robot.workspace().library.open();
    robot.until(|workspace| workspace.library.index.is_some())?;
    let document = &robot.workspace().document;
    let place = |name: &str| {
        let mut ids = document.ids().iter();
        let id = ids.find(|id| document.get(**id).is_some_and(|node| node.name == name));
        let id = *id.ok_or(format!("there is no {name}"))?;
        Ok::<_, String>(document.world_matrix(id).w_axis.truncate())
    };
    let from = place("Player")?;
    let way = (from - place("Camera")?)
        .with_y(0.0)
        .normalize_or(Vec3::NEG_Z);
    let above = Ray {
        origin: from + way * meters + Vec3::Y * 20.0,
        direction: Vec3::NEG_Y,
    };
    // A 2D game has no ground below.
    let ground = robot.workspace().ground_at(&above);
    let at = ground.map_or(from + way * meters, |found| found.1);
    robot.workspace().add_entry(entry, Place::At(at, None))?;
    robot.until(|workspace| workspace.library.added.is_some())?;
    robot
        .workspace()
        .library
        .added
        .clone()
        .unwrap_or(Err("nothing".into()))?;
    Ok((at, way))
}

fn play(
    robot: &mut Robot,
    recipe: &Recipe,
    view: &str,
    shop: &Path,
    folder: &Path,
) -> Result<(), String> {
    let (at, way) = put(robot, recipe, ("melt-gun", 5.0), shop, folder)?;
    let rock = crate::objects::find("Meltable rock").node(&robot.workspace().registry());
    let rock = robot.workspace().place(rock, None);
    let far = at + way * 4.5;
    robot.workspace().document.edit(rock, |node| {
        let text = format!(
            "(translation: ({}, {}, {}), scale: (3.0, 3.0, 3.0))",
            far.x, far.y, far.z
        );
        if let Ok(text) = real_scene::RawValue::from_ron(&text) {
            node.components.insert("Transform".into(), text.to_owned());
        }
    });
    robot.wait(5);
    robot.workspace().start();
    robot.wait(30);
    for (name, low) in lowest(robot) {
        println!(
            "{view}: {name} begins {:.2} above the stand's foot",
            low - at.y
        );
    }
    let picture = |robot: &mut Robot, name: &str, size| {
        robot.game_size(size);
        robot.save_game(&folder.join(format!("{view}-{name}.png")), size, true)
    };
    picture(robot, "stand", DESKTOP)?;
    robot.hold(&[KeyCode::KeyW], 45);
    if holder(robot).is_none() {
        picture(robot, "problem", DESKTOP)?;
        return Err("nobody took the gun".into());
    }
    for eyes in ["other", "eyes"] {
        for (key, way) in WAYS {
            robot.hold(&[key], 2);
            fire(robot, true);
            robot.wait(150);
            picture(robot, &format!("{eyes}-{way}"), DESKTOP)?;
            fire(robot, false);
            robot.wait(20);
        }
        println!(
            "{view}, {eyes}: held by {}",
            holder(robot).unwrap_or_default()
        );
        robot.hold(&[KeyCode::KeyV], 2);
        robot.wait(20);
    }
    robot.hold(&[KeyCode::KeyQ], 2);
    let world = &mut robot.workspace().shown().app.world;
    world.resource_mut::<Input>().touch_device = true;
    for (size, name) in PHONES.into_iter().zip(["wide", "high"]) {
        robot.game_size(size);
        robot.tap("Way 3", size)?;
        robot.wait(10);
        picture(robot, &format!("phone-{name}"), size)?;
    }
    for (level, line, times) in crate::console::recent(100, false) {
        println!("{level} {times}x {line}");
    }
    robot.workspace().stop();
    Ok(())
}

fn fire(robot: &mut Robot, on: bool) {
    let world = &mut robot.workspace().shown().app.world;
    world
        .resource_mut::<Input>()
        .set_mouse(MouseButton::Left, on);
}

/// The name of what holds the gun.
fn holder(robot: &mut Robot) -> Option<String> {
    let world = &mut robot.workspace().shown().app.world;
    let mut held = world.query::<(&Name, &ChildOf)>();
    let gun = held
        .iter(world)
        .find(|(name, _)| name.as_str() == "Melt Gun in hand");
    let parent = gun?.1.parent();
    Some(world.get::<Name>(parent)?.as_str().to_string())
}

/// How deep the rocks beside the stand reach.
fn lowest(robot: &mut Robot) -> Vec<(String, f32)> {
    let world = &mut robot.workspace().shown().app.world;
    let mut named = world.query::<(&Name, &MeshRenderer, &GlobalTransform)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let low = |mesh: &MeshRenderer, place: &GlobalTransform| {
        let vertices = &meshes.get(mesh.mesh)?.vertices;
        let high = vertices
            .iter()
            .map(|vertex| place.0.transform_point3(Vec3::from(vertex.position)).y);
        high.reduce(f32::min)
    };
    let all = named.iter(world);
    let all = all.filter(|(name, ..)| ["Large rock", "Rock"].contains(&name.as_str()));
    all.filter_map(|(name, mesh, place)| Some((name.as_str().to_string(), low(mesh, place)?)))
        .collect()
}
