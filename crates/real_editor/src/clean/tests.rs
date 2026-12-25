use std::path::PathBuf;

use real_engine::clean::CleanUp;
use real_engine::prelude::*;
use real_scene::{Prefabs, RawValue};

use super::Target;
use crate::document::{Id, Node};
use crate::panels::find_by_name;
use crate::pictures::Robot;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Dialog;

struct Folder(PathBuf);

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

fn open(name: &str) -> (Folder, Robot) {
    let name = format!("real_clean_{}_{name}", std::process::id());
    let folder = Folder(std::env::temp_dir().join(name));
    let mut robot = Robot::new(|_| {}, None);
    let recipe = Recipe::new("Test", Kind::ThreeD, Game::Empty);
    robot.editor.create(&folder.0, &recipe);
    robot.wait(3);
    (folder, robot)
}

fn add(
    robot: &mut Robot,
    name: &str,
    parent: Option<Id>,
    (x, scale): (f32, Vec3),
    parts: &[(&str, &str)],
) -> Id {
    let mut node = Node {
        name: name.into(),
        parent,
        ..Default::default()
    };
    node.set_transform(&Transform {
        translation: Vec3::new(x, 0.0, 0.0),
        scale,
        ..Default::default()
    });
    for (component, text) in parts {
        let text = RawValue::from_ron(text).unwrap().to_owned();
        node.components.insert(component.to_string(), text);
    }
    robot.workspace().document.add(node)
}

const DARK: (&str, &str) = ("MeshRenderer", r#"(mesh: "cube", material: "default")"#);
const SNOW: (&str, &str) = (
    "MeshRenderer",
    r#"(mesh: "cube", material: "snow and ice")"#,
);
const BODY: (&str, &str) = ("RigidBody", "()");

/// A cart: two crossing boxes, one inside, one of another material, a wheel
/// that turns by itself, and a lid that a script knows.
fn cart(robot: &mut Robot) -> Id {
    let cart = add(robot, "Cart", None, (5.0, Vec3::splat(2.0)), &[]);
    let inside = Some(cart);
    let long = Vec3::new(3.0, 1.0, 1.0);
    let tall = Vec3::new(1.0, 3.0, 1.0);
    add(robot, "Long", inside, (0.0, long), &[DARK]);
    add(robot, "Tall", inside, (0.0, tall), &[DARK]);
    add(robot, "Hidden", inside, (0.0, Vec3::splat(0.4)), &[DARK]);
    add(robot, "Snow", inside, (1.0, tall * 0.8), &[SNOW]);
    let wheel = add(robot, "Wheel", inside, (3.0, Vec3::ONE), &[DARK, BODY]);
    add(robot, "Rim", Some(wheel), (0.0, long * 0.5), &[DARK]);
    // One like it, which goes on sharing its mesh.
    let other = add(
        robot,
        "Other wheel",
        inside,
        (6.0, Vec3::ONE),
        &[DARK, BODY],
    );
    add(robot, "Other rim", Some(other), (0.0, long * 0.5), &[DARK]);
    add(robot, "Lid", inside, (-3.0, Vec3::ONE), &[DARK]);
    let script = "function update() find(\"Lid\") end";
    robot
        .workspace()
        .project
        .write("scripts/lid.lua", script)
        .unwrap();
    robot.workspace().commit();
    robot.wait(2);
    cart
}

/// The meshes an object shows, with the names of the objects that show them.
fn shown(robot: &mut Robot, id: Id) -> Vec<(String, usize)> {
    let live = robot.workspace().shown();
    let entity = live.entity(id).unwrap();
    let world = &live.app.world;
    let meshes = world.resource::<Assets<Mesh>>();
    let mut open = vec![entity];
    let mut all = Vec::new();
    while let Some(entity) = open.pop() {
        if let Some(shown) = world.get::<MeshRenderer>(entity) {
            let name = world.get::<Name>(entity).map(|name| name.to_string());
            let mesh = meshes.get(shown.mesh).unwrap();
            all.push((name.unwrap_or_default(), mesh.indices.len() / 3));
        }
        open.extend(world.get::<Children>(entity).into_iter().flatten());
    }
    all.sort();
    all
}

#[test]
fn objects_become_one_and_what_moves_stays() {
    let (_folder, mut robot) = open("objects");
    let cart = cart(&mut robot);
    let before = shown(&mut robot, cart);
    assert_eq!(before.len(), 9);
    robot.workspace().open_clean_up(Target::Objects(vec![cart]));
    robot
        .until(|workspace| {
            matches!(&workspace.dialog, Some(Dialog::CleanUp(cleaning)) if cleaning.is_settled())
        })
        .unwrap();
    let button = robot.spot("clean up now").unwrap();
    robot.click(button);
    robot.wait(2);
    assert!(robot.workspace().dialog.is_none());
    let after = shown(&mut robot, cart);
    let names: Vec<&str> = after.iter().map(|(name, _)| name.as_str()).collect();
    // The rim is part of the wheel now, the hidden box is gone.
    assert_eq!(
        names,
        ["Lid", "Other wheel", "Wheel", "default", "snow and ice"]
    );
    // In the mode for games, triangles stay whole: two crossing boxes of 12.
    assert_eq!(after[3].1, 24);
    let mesh = |robot: &mut Robot, name: &str| {
        let document = &robot.workspace().document;
        let wheel = document.get(find_by_name(document, name).unwrap());
        wheel.unwrap().components["MeshRenderer"]
            .get_ron()
            .to_string()
    };
    assert_eq!(mesh(&mut robot, "Wheel"), mesh(&mut robot, "Other wheel"));
    let place = {
        let live = robot.workspace().shown();
        let entity = live.entity(cart).unwrap();
        let place = live.app.world.get::<GlobalTransform>(entity).unwrap();
        place.translation()
    };
    assert_eq!(place, Vec3::new(5.0, 0.0, 0.0));
    let wheel = find_by_name(&robot.workspace().document, "Wheel").unwrap();
    let node = robot.workspace().document.get(wheel).cloned().unwrap();
    assert!(node.components.contains_key("RigidBody"));

    // The original is kept, and undo brings the objects back.
    let prefabs = &robot.workspace().live.app.world.resource::<Prefabs>().0;
    assert_eq!(
        prefabs["prefabs/Cart original.prefab.ron"].entities.len(),
        10
    );
    robot.workspace().undo();
    robot.wait(2);
    assert_eq!(shown(&mut robot, cart), before);
    robot.workspace().redo();
    robot.wait(2);
    assert_eq!(shown(&mut robot, cart), after);
    // It is still there after saving and opening it again.
    assert!(robot.workspace().save());
    let folder = robot.workspace().project.folder.clone();
    robot.editor.open(&folder);
    robot.wait(3);
    let cart = find_by_name(&robot.workspace().document, "Cart").unwrap();
    assert_eq!(shown(&mut robot, cart), after);
}

#[test]
fn a_model_gets_a_clean_version_and_keeps_its_file() {
    let (_folder, mut robot) = open("model");
    let cube = Mesh::cuboid(Vec3::ONE);
    let small = Mesh::cuboid(Vec3::splat(0.5));
    let paint = Material::lit(Vec4::new(1.0, 0.0, 0.0, 1.0));
    let model = |shapes: &[&Mesh]| {
        let shapes = shapes.iter().enumerate();
        let shapes = shapes.map(|(index, mesh)| (format!("Part {index}"), *mesh, Some(&paint)));
        real_engine::model::write_meshes(&shapes.collect::<Vec<_>>()).unwrap()
    };
    let workspace = robot.workspace();
    let file = model(&[&cube, &small]);
    workspace.project.write("models/box.glb", &file).unwrap();
    // The low-poly version is the same turned around: there the first is inside.
    let low = model(&[&small, &cube]);
    workspace.project.write("models/box_low.glb", low).unwrap();
    workspace.refresh();
    for _ in 0..2 {
        let node = Node {
            name: "box".into(),
            prefab: Some("models/box.glb".into()),
            ..Default::default()
        };
        workspace.document.add(node);
    }
    workspace.commit();
    robot.wait(2);

    let workspace = robot.workspace();
    let subject = workspace.to_clean(Target::File("models/box.glb".into()));
    let subject = subject.unwrap();
    let options = CleanUp::light();
    let plan = subject.plan(&workspace.live.app.world, true).unwrap();
    let cleaned = plan.clean(&options);
    // Each of the two materials shows in one of both versions, so none may go.
    assert_eq!(cleaned.full.before.draws, 2);
    assert_eq!(cleaned.full.buried, 12);
    assert_eq!(cleaned.low.unwrap().buried, 12);
    let written = workspace.use_cleaned(&subject, &plan, &cleaned, true);
    let written = written.unwrap();
    assert_eq!(written.replaced, 2);
    robot.wait(2);
    let workspace = robot.workspace();
    let clean = written.prefab.unwrap();
    assert_eq!(clean, "prefabs/box clean.prefab.ron");
    let all = workspace.made_from(&clean);
    assert_eq!(all.len(), 2);
    assert_eq!(workspace.project.read("models/box.glb").unwrap(), file);
    let live = workspace.shown();
    let mut both = live.app.world.query::<(&MeshRenderer, &LowPoly)>();
    assert!(both.iter(&live.app.world).count() >= 2);
    workspace.undo();
    assert_eq!(workspace.made_from("models/box.glb").len(), 2);

    // What shows nothing says so instead of doing something odd.
    let light = find_by_name(&workspace.document, "Sun").unwrap();
    let subject = workspace.to_clean(Target::Objects(vec![light])).unwrap();
    let problem = subject.plan(&workspace.live.app.world, true).err();
    assert!(problem.unwrap().contains("no mesh"));
}
