//! Where figures can walk, as the scene view shows it: with ramps, floors,
//! links and doors, in 3D and in 2D, while editing and while playing.

use std::path::Path;

use real_engine::prelude::*;

use super::Robot;
use crate::document::Id;
use crate::objects;
use crate::panels::find_by_name;
use crate::templates::{Angle, Camera, Game, Kind, Recipe};
use crate::workspace::Action;

fn add(robot: &mut Robot, kind: &str, name: &str, place: Transform, parts: &[(&str, &str)]) -> Id {
    let workspace = robot.workspace();
    let registry = workspace.registry();
    let mut node = objects::find(kind).node(&registry);
    node.name = name.into();
    node.set_transform(&place);
    for (part, text) in parts {
        let value = real_scene::RawValue::from_ron(text).unwrap();
        let (value, _) = registry.open(part, value).unwrap();
        node.components
            .insert(part.to_string(), registry.close(part, &value).unwrap());
    }
    workspace.document.add(node)
}

fn block(robot: &mut Robot, name: &str, at: [f32; 3], size: [f32; 3], tilt: f32) -> Id {
    let place = Transform {
        translation: at.into(),
        rotation: Quat::from_rotation_z(tilt),
        scale: size.into(),
    };
    add(robot, "Cube", name, place, &[])
}

/// A house with two floors, a ramp, a ladder, a gap and a crowd.
pub(super) fn course(robot: &mut Robot) {
    for name in ["Ground", "Scenery", "Box", "Box", "Ball"] {
        if let Some(id) = find_by_name(&robot.workspace().document, name) {
            robot.workspace().select(id, false);
            robot.workspace().run(Action::Delete);
        }
    }
    block(robot, "Ground", [0.0, -0.5, 0.0], [24.0, 1.0, 16.0], 0.0);
    block(
        robot,
        "Upper floor",
        [-7.0, 2.4, -3.0],
        [8.0, 0.2, 8.0],
        0.0,
    );
    // Its top ends flush with the upper floor.
    let (long, high) = (6.0f32, 2.5f32);
    let turn = -(high / long).atan();
    let middle = [long * 0.5 - 3.0 - 0.04, high * 0.5 - 0.09, -4.5];
    let length = long.hypot(high);
    block(robot, "Ramp", middle, [length, 0.2, 2.0], turn);
    block(robot, "Wall", [0.0, 1.0, 2.5], [0.4, 2.0, 7.0], 0.0);
    block(robot, "Wall", [5.0, 1.0, 0.5], [0.4, 2.0, 9.0], 0.0);
    for (x, z) in [(2.0, 1.0), (3.2, 5.0), (8.0, 2.0), (-5.0, 4.0)] {
        block(robot, "Pillar", [x, 1.0, z], [0.8, 2.0, 0.8], 0.4);
    }
    block(robot, "Island", [16.5, -0.5, 0.0], [5.0, 1.0, 8.0], 0.0);
    let at = |x: f32, y: f32, z: f32| Transform::from_xyz(x, y, z);
    let jump = [("NavLink", "(to: (3.6, 0.0, 0.0))")];
    add(robot, "Jump", "Jump", at(11.2, 0.0, 0.0), &jump);
    let climb = [("NavLink", "(kind: Climb, to: (-1.0, 2.5, 0.0))")];
    add(robot, "Ladder", "Ladder", at(-2.4, 0.0, -0.6), &climb);
    let goal = [("MeshRenderer", r#"(mesh: "sphere", material: "toon dots")"#)];
    add(robot, "Empty", "Goal", at(16.5, 0.5, 2.0), &goal);
    for (index, (x, y, z)) in [(-9.0, 1.0, 6.0), (-7.0, 1.0, 6.5), (-9.0, 3.5, -5.0)]
        .into_iter()
        .enumerate()
    {
        let follow = [("NavAgent", r#"(follow: "Goal", stop_distance: 1.0)"#)];
        let name = format!("Figure {}", index + 1);
        add(robot, "Walking figure", &name, at(x, y, z), &follow);
    }
}

/// Over the whole course.
pub(super) fn look(robot: &mut Robot) {
    let camera = &mut robot.workspace().camera;
    camera.turn_to(f32::to_radians(-20.0), f32::to_radians(-42.0));
    camera.look_at(Vec3::new(2.8, 0.0, 0.0), 8.2);
}

pub(super) fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("project-{}-walking", std::process::id()));
    let recipe = Recipe::new("Walking", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.size = (1600, 1000);
    course(robot);
    look(robot);
    robot.wait(20);
    robot.save_picture(&folder.join("1-off.png"))?;
    let button = robot.spot("walkable")?;
    robot.click(button);
    robot.wait(90);
    robot.save_picture(&folder.join("2-on.png"))?;
    let figure = find_by_name(&robot.workspace().document, "Figure 1").ok_or("no figure")?;
    robot.workspace().select(figure, false);
    robot.wait(20);
    robot.save_picture(&folder.join("3-agent.png"))?;
    let ladder = find_by_name(&robot.workspace().document, "Ladder").ok_or("no ladder")?;
    robot.workspace().select(ladder, false);
    robot.wait(20);
    robot.save_picture(&folder.join("4-ladder.png"))?;
    // The settings of an agent and of what is in its way.
    let nowhere = Transform::from_xyz(-3.0, 0.0, 6.0);
    let agent = add(robot, "Empty", "Agent", nowhere, &[("NavAgent", "()")]);
    robot.workspace().select(agent, false);
    robot.wait(40);
    robot.save_picture(&folder.join("4-settings.png"))?;
    let place = Transform::from_xyz(8.5, 1.0, -4.5);
    let area = add(robot, "No-go area", "No-go area", place, &[]);
    robot.workspace().select(area, false);
    let menu = robot.spot("menu Create")?;
    robot.click(menu);
    for (name, down) in [("4-create.png", 200.0), ("4-create-walking.png", 222.0)] {
        robot.wait(8);
        robot.point(egui::Pos2::new(220.0, down));
        robot.wait(40);
        robot.save_picture(&folder.join(name))?;
    }
    robot.click(menu);
    robot.wait(3);
    for id in [agent, area] {
        robot.workspace().select(id, false);
        robot.workspace().run(Action::Delete);
    }
    robot.workspace().selection.clear();
    robot.workspace().start();
    robot.workspace().show = Some(crate::workspace::Tab::Scene);
    robot.wait(100);
    robot.save_picture(&folder.join("5-playing.png"))?;
    robot.wait(200);
    robot.save_picture(&folder.join("6-playing.png"))?;
    robot.workspace().show = Some(crate::workspace::Tab::Game);
    robot.wait(10);
    robot.save_picture(&folder.join("7-game.png"))?;
    robot.workspace().stop();
    robot.wait(3);

    // From above, in 2D.
    let project = folder.join(format!("project-{}-walking-2d", std::process::id()));
    let recipe = Recipe::new("Walking 2D", Kind::TwoD, Game::Adventure);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.workspace().walking.shown = true;
    robot.wait(90);
    robot.save_picture(&folder.join("8-flat.png"))?;

    // The slime of the adventure comes around the wall, seen by every camera.
    for (number, kind, camera, angle) in [
        (9, Kind::ThreeD, Camera::ThirdPerson, Angle::TopDown),
        (10, Kind::ThreeD, Camera::ThirdPerson, Angle::Free),
        (11, Kind::TwoD, Camera::ThirdPerson, Angle::TopDown),
    ] {
        let mut recipe = Recipe::new("Slime", kind, Game::Adventure);
        if kind == Kind::ThreeD {
            (recipe.camera, recipe.angle) = (Some(camera), Some(angle));
        }
        let project = folder.join(format!("project-{}-{number}", std::process::id()));
        robot.editor.create(&project, &recipe);
        robot.wait(3);
        robot.workspace().walking.shown = true;
        robot.workspace().start();
        let flat = kind == Kind::TwoD;
        let mut put = |x: f32, away: f32| {
            let world = &mut robot.workspace().shown().app.world;
            let mut all = world.query::<(&Name, &mut Transform)>();
            for (name, mut at) in all.iter_mut(world) {
                if name.as_str() == "Player" {
                    at.translation = match flat {
                        true => Vec3::new(x, away, 0.5),
                        false => Vec3::new(x, 1.0, -away),
                    };
                }
            }
            robot.wait(20);
        };
        put(-8.0, -4.0);
        put(8.0, -1.0);
        // The free camera looks north, where the slime then comes from.
        put(0.5, if angle == Angle::Free { -6.0 } else { 5.0 });
        for part in 0..3 {
            robot.wait(42);
            robot.save_picture(&folder.join(format!("{number}-slime-{part}.png")))?;
        }
        robot.workspace().show = Some(crate::workspace::Tab::Scene);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{number}-way.png")))?;
        robot.workspace().stop();
        robot.wait(2);
    }
    Ok(())
}
