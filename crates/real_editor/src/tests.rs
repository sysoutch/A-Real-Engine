//! Drives the real panels with a made-up mouse, without graphics.

use std::path::PathBuf;

use egui::vec2;
use real_engine::prelude::*;

use crate::panels::find_by_name;
use crate::pictures::Robot;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::{Action, Dialog, Next};

/// A folder that is removed again at the end of the test.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let name = format!("real_editor_{}_{name}", std::process::id());
        Self(std::env::temp_dir().join(name))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// The project that tests of the editor itself work in.
fn empty(two_d: bool) -> Recipe {
    let kind = if two_d { Kind::TwoD } else { Kind::ThreeD };
    Recipe::new("Test", kind, Game::Empty)
}

fn height(robot: &mut Robot, name: &str) -> f32 {
    let id = find_by_name(&robot.workspace().document, name).unwrap();
    let live = robot.workspace().shown();
    let entity = live.entity(id).unwrap();
    let world = &live.app.world;
    world
        .get::<GlobalTransform>(entity)
        .unwrap()
        .translation()
        .y
}

#[test]
fn objects_can_be_dragged_undone_and_saved() {
    let folder = Folder::new("edit");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(true));
    robot.wait(3);
    let workspace = robot.workspace();
    workspace.run(Action::Create("Sprite", None));
    let id = workspace.selection[0];
    robot.wait(2);

    // In 2D, the camera looks at the new sprite, so the handles are in the
    // middle of the view.
    let view = robot.workspace().view_rect;
    let handle = view.center() + vec2(60.0, 0.0);
    robot.drag(handle, handle + vec2(100.0, 40.0));
    let place = |robot: &mut Robot| {
        let node = robot.workspace().document.get(id).cloned();
        node.unwrap().transform().unwrap().translation
    };
    let moved = place(&mut robot);
    assert!(moved.x > 0.5, "{moved}");
    assert_eq!(moved.y, 0.0);

    robot.workspace().undo();
    robot.wait(1);
    assert_eq!(place(&mut robot), Vec3::ZERO);
    robot.workspace().redo();
    robot.wait(1);
    assert_eq!(place(&mut robot), moved);

    assert!(robot.workspace().save());
    let scene = robot.workspace().scene_name.clone();
    robot.workspace().go(Next::Scene(scene));
    robot.wait(2);
    assert!(!robot.workspace().is_changed());
    let id = find_by_name(&robot.workspace().document, "Sprite").unwrap();
    let node = robot.workspace().document.get(id).cloned().unwrap();
    assert_eq!(node.transform().unwrap().translation, moved);
}

#[test]
fn clicking_selects_what_is_under_the_mouse() {
    let folder = Folder::new("pick");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(3);
    let ball = find_by_name(&robot.workspace().document, "Ball").unwrap();
    robot.workspace().select(ball, false);
    robot.workspace().run(Action::Focus);
    robot.workspace().selection.clear();
    robot.wait(2);
    let center = robot.workspace().view_rect.center();
    robot.click(center);
    assert_eq!(robot.workspace().selection, [ball]);
}

#[test]
fn interfaces_are_arranged_in_the_game_view() {
    let folder = Folder::new("interface");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    robot.workspace().run(Action::Create("Button", None));
    let button = robot.workspace().selection[0];
    robot.workspace().selection.clear();
    robot.wait(3);
    let center = robot.workspace().game_rect.center();
    robot.click(center);
    assert_eq!(robot.workspace().selection, [button]);
    robot.drag(center, center + vec2(50.0, 30.0));
    let rect = robot.workspace().game_rect;
    let area = robot.workspace().element_area(button).unwrap();
    let moved = area.center() - Vec2::new(rect.width(), rect.height()) * 0.5;
    assert!((moved - Vec2::new(50.0, 30.0)).length() < 2.0, "{moved}");

    // Lists follow the order of the hierarchy, also after a change.
    robot.workspace().run(Action::Create("List", None));
    let list = robot.workspace().selection[0];
    let names = ["Text", "Slider", "Image"];
    let ids = names.map(|name| {
        robot.workspace().run(Action::Create(name, Some(list)));
        robot.workspace().selection[0]
    });
    robot.wait(2);
    let document = &mut robot.workspace().document;
    document.reparent(&[ids[2]], Some(list), Some(ids[0]));
    robot.wait(2);
    let top = |robot: &mut Robot, id| robot.workspace().element_area(id).unwrap().min.y;
    let tops = [ids[2], ids[0], ids[1]].map(|id| top(&mut robot, id));
    assert!(tops[0] < tops[1] && tops[1] < tops[2], "{tops:?}");
}

#[test]
fn playing_never_changes_the_scene() {
    let folder = Folder::new("play");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(2);
    let before = height(&mut robot, "Ball");
    robot.workspace().start();
    robot.wait(60);
    assert!(height(&mut robot, "Ball") < before - 1.0);
    robot.workspace().stop();
    robot.wait(1);
    assert_eq!(height(&mut robot, "Ball"), before);
    assert!(!robot.workspace().is_changed());
}

#[test]
fn scripts_can_be_changed_while_the_game_runs() {
    let folder = Folder::new("script");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let ball = find_by_name(&robot.workspace().document, "Ball").unwrap();
    let file = robot
        .workspace()
        .new_script("big lift", Some(ball), false)
        .unwrap();
    assert_eq!(file, "scripts/big lift.lua");
    let text = std::fs::read_to_string(folder.0.join(&file)).unwrap();
    assert!(text.starts_with("local BigLift = {"), "{text}");

    let lift = |height: u32| {
        format!(
            "local L = {{ x = 1 }} function L:update() \
             self.entity.position = vec(0, {height}, 0) end return L"
        )
    };
    robot.workspace().project.write(&file, &lift(50)).unwrap();
    robot.workspace().refresh();
    robot.workspace().start();
    robot.wait(5);
    assert!((height(&mut robot, "Ball") - 50.0).abs() < 1.0);
    robot.workspace().project.write(&file, &lift(90)).unwrap();
    robot.workspace().refresh();
    robot.wait(5);
    assert!((height(&mut robot, "Ball") - 90.0).abs() < 1.0);
}

#[test]
fn new_csharp_scripts_have_a_class_of_their_own() {
    let folder = Folder::new("csharp");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let mut create = |name: &str| robot.workspace().new_script(name, None, true).unwrap();
    let files = [create("big enemy"), create("big enemy"), create("camera")];
    let classes = ["BigEnemy", "BigEnemy2", "MyCamera"];
    for (file, class) in files.iter().zip(classes) {
        let text = std::fs::read_to_string(folder.0.join(file)).unwrap();
        let start = format!("public class {class} : Script\n");
        assert!(text.starts_with(&start), "{file}: {text}");
    }
    if !real_script::dotnet::can_compile() {
        return;
    }
    // All of them compile, and the inspector shows their settings.
    let started = std::time::Instant::now();
    loop {
        let world = &mut robot.workspace().live.app.world;
        match real_script::properties(world, &files[1]) {
            Ok(settings) => return assert_eq!(settings.len(), 1),
            Err(problem) if started.elapsed().as_secs() > 60 => panic!("{problem}"),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(20)),
        }
    }
}

#[test]
fn models_can_be_imported_placed_and_unpacked() {
    let folder = Folder::new("model");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    // The files of a model as they come from another program.
    let source = folder.0.join(".source");
    std::fs::create_dir_all(&source).unwrap();
    let text = r#"{
        "asset": {"version": "2.0"}, "scenes": [{"nodes": [0]}],
        "nodes": [{"name": "Pole", "translation": [0, 4, 0], "children": [1]},
            {"name": "Flag", "mesh": 0}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "material": 0}]}],
        "materials": [{"name": "Cloth", "emissiveFactor": [1, 0, 0]}],
        "accessors": [{"bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3",
            "min": [0, 0, 0], "max": [1, 1, 0]}],
        "bufferViews": [{"buffer": 0, "byteLength": 36}],
        "buffers": [{"uri": "flag.bin", "byteLength": 36}]
    }"#;
    let corners = [0.0f32, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0];
    let bytes: Vec<u8> = corners.iter().flat_map(|c| c.to_le_bytes()).collect();
    std::fs::write(source.join("flag.bin"), bytes).unwrap();
    std::fs::write(source.join("flag.gltf"), text).unwrap();

    let workspace = robot.workspace();
    workspace.import(vec![source.join("flag.gltf"), source.join("flag.bin")]);
    let kind = real_runtime::AssetKind::Model;
    workspace.drop_asset(kind, "models/flag.glb", Vec3::X, None);
    let flag = workspace.selection[0];
    robot.wait(2);
    let parts = |robot: &mut Robot| {
        let live = robot.workspace().shown();
        let world = &mut live.app.world;
        let mut parts = world.query::<(&GlobalTransform, &MeshRenderer, &Name)>();
        let part = parts.iter(world).find(|part| part.2.as_str() == "Flag");
        part.map(|part| part.0.translation())
    };
    assert_eq!(parts(&mut robot), Some(Vec3::new(1.0, 4.0, 0.0)));

    robot.workspace().run(Action::Unpack(flag));
    robot.wait(2);
    assert_eq!(parts(&mut robot), Some(Vec3::new(1.0, 4.0, 0.0)));
    let document = &robot.workspace().document;
    let pole = find_by_name(document, "Pole").unwrap();
    assert_eq!(document.get(pole).unwrap().parent, Some(flag));
    let copy = robot
        .workspace()
        .new_material(Some("models/flag.glb#Cloth"));
    assert_eq!(copy, "materials/Cloth.material.ron");
    let materials = &robot.workspace().document.materials;
    assert_eq!(materials[&copy].emissive, Vec3::X);
}

#[test]
fn unsaved_work_can_be_recovered() {
    let folder = Folder::new("recover");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.workspace().run(Action::Create("Sphere", None));
    robot.workspace().new_material(Some("water"));
    robot.wait(1);
    robot.workspace().write_recovery();

    // Closing without an answer keeps the copy for the next time.
    robot.editor.open(&folder.0);
    robot.wait(1);
    robot.editor.close();
    robot.wait(1);
    assert!(robot.editor.quit);
    robot.editor.open(&folder.0);
    robot.wait(1);

    let workspace = robot.workspace();
    assert!(find_by_name(&workspace.document, "Sphere").is_none());
    let Some(Dialog::Recover(recovery)) = workspace.dialog.take() else {
        panic!("nothing to recover");
    };
    workspace.recover(*recovery);
    assert!(find_by_name(&workspace.document, "Sphere").is_some());
    assert_eq!(workspace.document.materials.len(), 1);
    assert!(workspace.is_changed() && workspace.can_undo());
}

#[test]
fn prefabs_keep_what_they_were_made_from() {
    let folder = Folder::new("prefab");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(2);
    let ball = find_by_name(&robot.workspace().document, "Ball").unwrap();
    robot.workspace().run(Action::MakePrefab(ball));
    robot.workspace().select(ball, false);
    robot.workspace().run(Action::Duplicate);
    robot.wait(2);
    let ids = [ball, robot.workspace().selection[0]];
    assert_ne!(ids[0], ids[1]);
    for id in ids {
        let live = robot.workspace().shown();
        let entity = live.entity(id).unwrap();
        assert!(live.app.world.get::<MeshRenderer>(entity).is_some());
    }
}

#[test]
fn models_move_while_editing_and_playing() {
    let folder = Folder::new("animation");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let source = folder.0.join(".source");
    std::fs::create_dir_all(&source).unwrap();
    let hero = include_bytes!("../../../games/coin_rush/models/hero.glb");
    std::fs::write(source.join("hero.glb"), hero).unwrap();
    let workspace = robot.workspace();
    workspace.import(vec![source.join("hero.glb")]);
    let kind = real_runtime::AssetKind::Model;
    workspace.drop_asset(kind, "models/hero.glb", Vec3::ZERO, None);
    let hero = workspace.selection[0];
    robot.wait(2);
    let hand = |robot: &mut Robot| {
        let world = &mut robot.workspace().shown().app.world;
        let mut parts = world.query::<(&Name, &Transform)>();
        let hand = parts
            .iter(world)
            .find(|part| part.0.as_str() == "Hand left");
        *hand.unwrap().1
    };
    // It stands with bent arms.
    assert_ne!(hand(&mut robot).rotation, Quat::IDENTITY);
    robot.workspace().start();
    robot.wait(5);
    assert_ne!(hand(&mut robot).rotation, Quat::IDENTITY);
    robot.workspace().stop();

    // Parts that are moved by hand stay there.
    robot.workspace().run(Action::Unpack(hero));
    robot.wait(2);
    let workspace = robot.workspace();
    let part = find_by_name(&workspace.document, "Hand left").unwrap();
    let place = Transform::from_xyz(0.0, 1.0, 0.0);
    workspace
        .document
        .edit(part, |node| node.set_transform(&place));
    robot.wait(2);
    assert_eq!(hand(&mut robot).translation, Vec3::Y);
    robot.workspace().animate = false;
    robot.wait(2);
    assert_eq!(hand(&mut robot), place);
}

/// The path a new user takes: from the empty hub to a running project and
/// back.
#[test]
fn the_hub_makes_opens_and_forgets_projects() {
    use crate::hub::Page;
    use crate::templates::{Angle, Camera, Platform};

    let folder = Folder::new("hub");
    let mut robot = Robot::new(|_| {}, None);
    let click = |robot: &mut Robot, name: &str| {
        robot.wait(2);
        let spot = robot.editor.hub.spot(name);
        let spot = spot.unwrap_or_else(|| panic!("the hub shows no {name}"));
        robot.click(spot.center());
    };
    click(&mut robot, "new project");
    assert_eq!(robot.editor.hub.page, Page::NewProject);

    // Without a folder, nothing can be made.
    click(&mut robot, "create");
    assert!(robot.editor.workspace.is_none());
    robot.editor.hub.place = folder.0.display().to_string();
    robot.editor.hub.recipe.name = "Racer".into();

    click(&mut robot, "game Kart");
    click(&mut robot, "platform Mobile");
    let recipe = robot.editor.hub.recipe.clone();
    assert_eq!(recipe.game, Game::Kart);
    assert_eq!(recipe.platforms, [Platform::Desktop, Platform::Mobile]);
    assert_eq!(
        (recipe.camera, recipe.angle),
        (Some(Camera::ThirdPerson), Some(Angle::Free))
    );
    // A kart cannot be seen from the side: the click changes nothing.
    click(&mut robot, "angle Sidescroller");
    assert_eq!(robot.editor.hub.recipe, recipe);
    click(&mut robot, "angle Isometric");
    click(&mut robot, "camera Both");
    assert_eq!(robot.editor.hub.recipe.angle, Some(Angle::Isometric));
    // First person has no angle, and 2D has neither.
    click(&mut robot, "camera First person");
    assert_eq!(robot.editor.hub.recipe.angle, None);
    click(&mut robot, "kind 2D");
    let recipe = robot.editor.hub.recipe.clone();
    assert_eq!((recipe.camera, recipe.angle), (None, Some(Angle::TopDown)));
    // The last platform stays.
    click(&mut robot, "platform Desktop");
    click(&mut robot, "platform Mobile");
    assert_eq!(robot.editor.hub.recipe.platforms, [Platform::Mobile]);

    click(&mut robot, "create");
    robot.wait(3);
    let project = folder.0.join("Racer");
    let settings = robot.workspace().project.settings.clone();
    assert_eq!(settings.name, "Racer");
    assert!(settings.two_d);
    assert_eq!(settings.platforms, [Platform::Mobile]);
    assert!(project.join("scripts/kart.lua").exists());
    assert!(project.join("scripts/touch.lua").exists());
    // It plays at once.
    robot.workspace().start();
    robot.wait(30);
    robot.workspace().stop();

    robot.workspace().go(Next::CloseProject);
    robot.wait(3);
    assert!(robot.editor.workspace.is_none());
    assert_eq!(robot.editor.hub.page, Page::Projects);
    assert_eq!(robot.editor.hub.recent.entries.len(), 1);
    // The next project does not get the same name.
    assert_eq!(robot.editor.hub.recipe.name, "My game");

    click(&mut robot, "open Racer");
    robot.wait(3);
    assert_eq!(robot.workspace().project.folder, project);
    robot.workspace().go(Next::CloseProject);
    robot.wait(3);
    click(&mut robot, "remove Racer");
    assert!(robot.editor.hub.recent.entries.is_empty());
    assert!(project.join("project.ron").exists(), "the folder stays");
}

/// A folder with something in it is never written into.
#[test]
fn projects_are_not_made_over_other_files() {
    let folder = Folder::new("taken");
    std::fs::create_dir_all(&folder.0).unwrap();
    std::fs::write(folder.0.join("notes.txt"), "mine").unwrap();
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    assert!(robot.editor.workspace.is_none());
    assert!(robot.editor.hub.problem.is_some());
    assert!(!folder.0.join("project.ron").exists());
}
