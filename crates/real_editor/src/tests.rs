//! Drives the real panels with a made-up mouse, without graphics.

use std::path::PathBuf;

use egui::vec2;
use real_engine::prelude::*;
use real_engine::render::{BouncedLight, LightGrid};

use crate::panels::find_by_name;
use crate::pictures::Robot;
use crate::scripts::ScriptLanguage;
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
fn a_running_game_knows_which_images_belong_together() {
    let folder = Folder::new("looks");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(true));
    robot.wait(1);
    std::fs::create_dir_all(folder.0.join("images")).unwrap();
    for name in ["hero", "hero_pixel", "hero_normal"] {
        let file = folder.0.join(format!("images/{name}.png"));
        image::RgbaImage::new(2, 2).save(file).unwrap();
    }
    robot.workspace().refresh();
    robot.workspace().start();
    robot.wait(2);
    let world = &robot.workspace().shown().app.world;
    let hero = world.resource::<Assets<Image>>().find("images/hero.png");
    let hero = hero.unwrap();
    assert!(world.resource::<PixelImages>().get(hero).is_some());
    assert!(world.resource::<NormalImages>().get(hero).is_some());
}

#[test]
fn bounced_light_stays_while_playing() {
    let folder = Folder::new("light");
    let mut robot = Robot::new(|_| {}, None);
    let recipe = Recipe::new("Test", Kind::ThreeD, Game::Room);
    robot.editor.create(&folder.0, &recipe);
    robot.wait(1);
    robot.workspace().start();
    robot.wait(2);
    let world = &mut robot.workspace().shown().app.world;
    let light = world.query::<&BouncedLight>().single(world).unwrap();
    let grid = light.grid.expect("the light is known");
    assert!(world.resource::<Assets<LightGrid>>().get(grid).is_some());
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
        .new_script("big lift", Some(ball), ScriptLanguage::Lua)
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
    robot.workspace().project.write(&file, lift(50)).unwrap();
    robot.workspace().refresh();
    robot.workspace().start();
    robot.wait(5);
    assert!((height(&mut robot, "Ball") - 50.0).abs() < 1.0);
    robot.workspace().project.write(&file, lift(90)).unwrap();
    robot.workspace().refresh();
    robot.wait(5);
    assert!((height(&mut robot, "Ball") - 90.0).abs() < 1.0);
}

#[test]
fn shader_files_are_given_to_materials_and_mended_while_the_game_runs() {
    let folder = Folder::new("shader");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let file = robot.workspace().new_shader("paint", None).unwrap();
    assert_eq!(file, "shaders/paint.wgsl");
    assert_eq!(robot.workspace().shader(&file).unwrap().problem, None);

    // Dropped onto an object, it goes into the object's material.
    let ball = find_by_name(&robot.workspace().document, "Ball").unwrap();
    robot.workspace().drop_shader(&file, Some(ball));
    let material = robot.workspace().material_of(ball).unwrap();
    let shader = robot.workspace().document.materials[&material]
        .shader
        .clone();
    assert_eq!(shader.as_deref(), Some(&*file));
    robot.wait(3);

    // Both the scene and the running game get a mistake, and its cure.
    robot.workspace().start();
    robot.wait(2);
    let problems = |robot: &mut Robot| {
        let workspace = robot.workspace();
        let editing = workspace.shader(&file).unwrap().problem.clone();
        let world = &workspace.shown().app.world;
        let shaders = world.resource::<Assets<Shader>>();
        let playing = shaders.get(shaders.find(&file).unwrap()).unwrap();
        assert_eq!(editing, playing.problem);
        editing
    };
    assert_eq!(problems(&mut robot), None);
    let start = "fn surface(at: Place, look: Look) -> Look {\n";
    let project = &robot.workspace().project;
    project
        .write(&file, format!("{start}    return lok;\n}}"))
        .unwrap();
    robot.workspace().refresh();
    assert_eq!(problems(&mut robot).unwrap().line, Some(2));
    let project = &robot.workspace().project;
    project
        .write(&file, format!("{start}    return look;\n}}"))
        .unwrap();
    robot.workspace().refresh();
    assert_eq!(problems(&mut robot), None);

    // A file that is gone is a mistake too.
    std::fs::remove_file(folder.0.join(&file)).unwrap();
    robot.workspace().refresh();
    assert!(problems(&mut robot).is_some());
}

#[test]
fn new_csharp_scripts_have_a_class_of_their_own() {
    let folder = Folder::new("csharp");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let mut create = |name: &str| {
        robot
            .workspace()
            .new_script(name, None, ScriptLanguage::CSharp)
            .unwrap()
    };
    let files = [create("big enemy"), create("big enemy"), create("camera")];
    let classes = ["BigEnemy", "BigEnemy2", "MyCamera"];
    for (file, class) in files.iter().zip(classes) {
        assert_eq!(*file, format!("scripts/{class}.cs"));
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
fn javascript_and_typescript_come_with_help_for_code_editors() {
    let folder = Folder::new("javascript");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let read = |file: &str| std::fs::read_to_string(folder.0.join(file)).ok();
    let workspace = robot.workspace();
    assert_eq!(workspace.usual_language(), ScriptLanguage::Lua);
    assert_eq!(read("tsconfig.json"), None);
    let mut create = |name: &str, language| workspace.new_script(name, None, language).unwrap();
    let files = [
        create("big enemy", ScriptLanguage::JavaScript),
        create("big enemy", ScriptLanguage::TypeScript),
        create("camera", ScriptLanguage::TypeScript),
    ];
    let names = [
        "scripts/big enemy.js",
        "scripts/big enemy.ts",
        "scripts/camera.ts",
    ];
    assert_eq!(files, names);
    for (file, class) in files.iter().zip(["BigEnemy", "BigEnemy", "MyCamera"]) {
        let text = read(file).unwrap();
        let start = format!("export default class {class} extends Script {{\n");
        assert!(text.starts_with(&start), "{file}: {text}");
    }
    assert_eq!(workspace.usual_language(), ScriptLanguage::TypeScript);
    assert!(read(".editor/real-engine.d.ts")
        .unwrap()
        .contains("class Script"));
    // What the user changed in it stays.
    workspace.project.write("tsconfig.json", "{}").unwrap();
    workspace.refresh();
    workspace.prepare_scripts();
    assert_eq!(read("tsconfig.json").unwrap(), "{}");
    // The inspector shows the settings of all of them.
    for file in &files {
        let world = &mut workspace.live.app.world;
        assert_eq!(real_script::properties(world, file).unwrap().len(), 1);
    }
}

/// With the mouse only: open a folder in the assets, pull a material out of it
/// onto an object, and use the buttons that float over the scene.
#[test]
fn assets_can_be_dragged_into_the_scene() {
    let folder = Folder::new("drag");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(3);
    let kind = real_runtime::AssetKind::Material;
    let name = robot.workspace().new_material(None);
    robot.workspace().content.folder = Some(kind);
    let ball = find_by_name(&robot.workspace().document, "Ball").unwrap();
    robot.workspace().select(ball, false);
    robot.workspace().run(Action::Focus);
    robot.wait(3);
    let from = robot.spot(&format!("asset {name}")).unwrap();
    let to = robot.workspace().view_rect.center();
    robot.drag(from, to);
    let node = robot.workspace().document.get(ball).unwrap().clone();
    let mesh = node.components["MeshRenderer"].get_ron().to_string();
    assert!(mesh.contains(&name), "{mesh}");

    // A click on a tool does not reach the scene behind it.
    let corner = robot.workspace().view_rect.min;
    robot.workspace().select(ball, false);
    robot.click(corner + vec2(8.0 + 2.0 + 14.0 + 60.0, 25.0));
    assert_eq!(robot.workspace().tool, crate::gizmo::Tool::Rotate);
    assert_eq!(robot.workspace().selection, [ball]);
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
fn objects_are_replaced_with_another_model_and_it_can_be_undone() {
    let folder = Folder::new("replace");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let workspace = robot.workspace();
    for name in [
        "models/tree.gltf",
        "models/tree_low.gltf",
        "models/rock.gltf",
    ] {
        workspace
            .project
            .write(name, crate::pictures::SQUARE)
            .unwrap();
    }
    workspace.refresh();
    let model = real_runtime::AssetKind::Model;
    let places = [Vec3::new(1.0, 0.0, 2.0), Vec3::new(-4.0, 0.0, 0.5)];
    let trees = places.map(|place| {
        workspace.drop_asset(model, "models/tree.gltf", place, None);
        workspace.selection[0]
    });
    // The first one has a name of its own, something inside it, and a
    // component that was added.
    workspace
        .document
        .edit(trees[0], |node| node.name = "Old oak".into());
    workspace.run(Action::Create("Point light", Some(trees[0])));
    let light = workspace.selection[0];
    workspace.add_component(trees[0], "RigidBody");
    workspace.run(Action::Create("Cube", None));
    let cube = workspace.selection[0];
    assert_eq!(workspace.alike(trees[0]), trees);
    assert!(workspace.alike(cube).is_empty());
    let partner = workspace.partner("models/tree.gltf");
    assert_eq!(partner, Some(("models/tree_low.gltf".into(), true)));
    let partner = workspace.partner("models/tree_low.gltf");
    assert_eq!(partner, Some(("models/tree.gltf".into(), false)));
    assert_eq!(workspace.partner("models/rock.gltf"), None);
    robot.wait(2);
    let before = robot.workspace().document.clone();

    // What is drawn for an object: the names of its meshes.
    let meshes = |robot: &mut Robot, id| {
        let live = robot.workspace().shown();
        let world = &mut live.app.world;
        let mut parts = world.query::<(Entity, &MeshRenderer)>();
        let parts: Vec<_> = parts.iter(world).map(|(e, r)| (e, r.mesh)).collect();
        let names = live.app.world.resource::<Assets<Mesh>>();
        let own = parts.iter().filter(|part| live.id_of(part.0) == Some(id));
        let own = own.map(|part| names.name(part.1).unwrap_or_default().to_string());
        own.collect::<Vec<_>>()
    };
    assert_eq!(meshes(&mut robot, trees[0]).len(), 1);
    assert!(meshes(&mut robot, trees[0])[0].starts_with("models/tree.gltf#"));

    // One of them, through the menu of its row.
    let row = robot.spot("row Old oak").unwrap();
    robot.right_click(row);
    let entry = robot.spot("Replace with low-poly version").unwrap();
    robot.click(entry);
    robot.wait(2);
    let document = robot.workspace().document.clone();
    let first = document.get(trees[0]).unwrap();
    assert_eq!(first.prefab.as_deref(), Some("models/tree_low.gltf"));
    assert_eq!(first.name, "Old oak");
    assert_eq!(first.transform().unwrap().translation, places[0]);
    assert!(first.components.contains_key("RigidBody"));
    assert_eq!(document.get(light).unwrap().parent, Some(trees[0]));
    assert_eq!(document.ids(), before.ids());
    assert_eq!(document.get(trees[1]), before.get(trees[1]));
    assert!(meshes(&mut robot, trees[0])[0].starts_with("models/tree_low.gltf#"));
    assert!(meshes(&mut robot, trees[1])[0].starts_with("models/tree.gltf#"));
    let one_replaced = document;

    // All that are like the second one. The first is no longer among them.
    robot
        .workspace()
        .run(Action::Replace(trees[1], "models/rock.gltf".into(), true));
    robot.wait(2);
    let document = robot.workspace().document.clone();
    let second = document.get(trees[1]).unwrap();
    assert_eq!(second.prefab.as_deref(), Some("models/rock.gltf"));
    assert_eq!(second.name, "rock");
    assert_eq!(second.transform().unwrap().translation, places[1]);
    assert_eq!(document.get(trees[0]), one_replaced.get(trees[0]));

    // Both at once, as one step.
    robot.workspace().document.edit(trees[1], |node| {
        node.prefab = Some("models/tree_low.gltf".into())
    });
    robot.wait(1);
    let two_alike = robot.workspace().document.clone();
    robot
        .workspace()
        .run(Action::Replace(trees[0], "models/tree.gltf".into(), true));
    robot.wait(2);
    let document = robot.workspace().document.clone();
    for (tree, place) in trees.into_iter().zip(places) {
        let node = document.get(tree).unwrap();
        assert_eq!(node.prefab.as_deref(), Some("models/tree.gltf"));
        assert_eq!(node.transform().unwrap().translation, place);
        assert!(meshes(&mut robot, tree)[0].starts_with("models/tree.gltf#"));
    }
    assert_eq!(document.get(trees[0]).unwrap().name, "Old oak");
    assert_eq!(document.get(light).unwrap().parent, Some(trees[0]));
    let light_shown = robot.workspace().shown().entity(light);
    assert!(light_shown.is_some());

    robot.workspace().undo();
    robot.wait(1);
    assert!(robot.workspace().document.is_same(&two_alike));
    for _ in 0..2 {
        robot.workspace().undo();
    }
    robot.wait(1);
    assert!(robot.workspace().document.is_same(&one_replaced));
    robot.workspace().undo();
    robot.wait(1);
    assert!(robot.workspace().document.is_same(&before));
    assert!(meshes(&mut robot, trees[0])[0].starts_with("models/tree.gltf#"));

    // What changed a component of the old prefab is left out, what was added
    // stays.
    let lamp = r#"(version: 1, entities: [(name: Some("lamp"), components: {"PointLight": ()})])"#;
    let workspace = robot.workspace();
    workspace
        .project
        .write("prefabs/lamp.prefab.ron", lamp)
        .unwrap();
    workspace.refresh();
    let prefab = real_runtime::AssetKind::Prefab;
    workspace.drop_asset(prefab, "prefabs/lamp.prefab.ron", Vec3::Y, None);
    let lamp = workspace.selection[0];
    workspace.add_component(lamp, "PointLight");
    workspace.add_component(lamp, "RigidBody");
    workspace.run(Action::Replace(lamp, "models/rock.gltf".into(), false));
    robot.wait(2);
    let node = robot.workspace().document.get(lamp).cloned().unwrap();
    assert_eq!(node.name, "rock");
    let kept: Vec<&str> = node.components.keys().map(String::as_str).collect();
    assert_eq!(kept, ["RigidBody", "Transform"]);
    assert_eq!(node.transform().unwrap().translation, Vec3::Y);
    robot.workspace().undo();
    robot.wait(1);
    assert!(robot.workspace().document.get(lamp).is_none());
    assert!(robot.workspace().document.is_same(&before));

    // While the game runs, the scene stays as it is.
    robot.workspace().start();
    robot
        .workspace()
        .run(Action::Replace(trees[0], "models/rock.gltf".into(), true));
    robot.workspace().stop();
    assert!(robot.workspace().document.is_same(&before));
}

#[test]
fn the_game_view_shows_other_qualities() {
    let folder = Folder::new("quality");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.workspace().show = Some(crate::workspace::Tab::Game);
    robot.wait(3);
    let before = robot.workspace().document.clone();
    let low = robot.spot("quality Low").unwrap();
    robot.click(low);
    let auto = robot.spot("quality Auto").unwrap();
    robot.click(auto);
    let wanted = Quality {
        level: QualityLevel::Low,
        auto_tune: true,
        ..Default::default()
    };
    assert_eq!(robot.workspace().quality_shown(), wanted);
    let details = robot.spot("quality details").unwrap();
    robot.click(details);
    robot.wait(2);
    let sharp = robot.spot("shadows Ultra").unwrap();
    robot.click(sharp);
    let mut wanted = wanted;
    wanted.set_part(QualityPart::Shadows, Some(Detail::Ultra));
    assert_eq!(robot.workspace().quality_shown(), wanted);
    // It is not part of the scene.
    assert!(robot.workspace().document.is_same(&before));
    assert!(!robot.workspace().is_changed());

    // The game starts with it, and what it changes itself is shown.
    robot.workspace().start();
    robot.wait(2);
    assert_eq!(robot.workspace().quality_shown(), wanted);
    let play = robot.workspace().play.as_mut().unwrap();
    play.live.app.world.resource_mut::<Quality>().level = QualityLevel::Medium;
    robot.wait(2);
    let ultra = robot.spot("quality Ultra").unwrap();
    robot.click(ultra);
    assert_eq!(robot.workspace().quality_shown().level, QualityLevel::Ultra);
    robot.workspace().stop();
    robot.wait(2);
    assert_eq!(robot.workspace().quality_shown().level, QualityLevel::Ultra);
    assert!(robot.workspace().quality.auto_tune);
}

#[test]
fn unsaved_work_can_be_recovered() {
    let folder = Folder::new("recover");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    // An empty project brings a few materials of its own.
    let materials = robot.workspace().document.materials.len();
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
    assert_eq!(workspace.document.materials.len(), materials + 1);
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

/// A project where the ball is a prefab, and a second scene object is one too.
fn with_a_prefab(folder: &Folder) -> Robot {
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(2);
    let ball = find_by_name(&robot.workspace().document, "Ball").unwrap();
    robot.workspace().run(Action::MakePrefab(ball));
    robot.workspace().save();
    robot.workspace().select(ball, false);
    robot.wait(2);
    robot
}

const BALL: &str = "prefabs/Ball.prefab.ron";

#[test]
fn a_prefab_is_edited_by_hand_and_left_again() {
    let folder = Folder::new("prefab_hand");
    let mut robot = with_a_prefab(&folder);
    let scene = robot.workspace().document.clone();

    // The button in the inspector opens it, and the bar has the way back.
    assert!(robot.workspace().spot("leave prefab").is_none());
    let edit = robot.spot("edit prefab").unwrap();
    robot.click(edit);
    robot.wait(2);
    assert_eq!(robot.workspace().open_name(), BALL);
    let root = robot.workspace().selection[0];
    assert!(robot.workspace().is_root(root));
    // The hub's picture is of the scene.
    robot.workspace().is_drawn = true;
    assert!(!robot.workspace().wants_last_portrait());
    robot.workspace().is_drawn = false;
    robot.workspace().start();
    assert!(robot.workspace().play.is_none());

    // The first object can be neither removed nor dragged out.
    robot.workspace().run(Action::SelectAll);
    robot.workspace().run(Action::Delete);
    assert_eq!(robot.workspace().document.ids(), [root]);
    robot.workspace().document.remove(&[root]);
    robot.wait(1);
    assert_eq!(robot.workspace().document.ids(), [root]);

    // Something new keeps its place in the world and gets inside.
    robot.workspace().run(Action::Create("Cube", None));
    let cube = robot.workspace().selection[0];
    robot.wait(2);
    let node = robot.workspace().document.get(cube).cloned().unwrap();
    assert_eq!(node.parent, Some(root));
    robot.workspace().undo();
    robot.wait(1);
    assert!(!robot.workspace().is_changed());
    robot.workspace().redo();
    robot.wait(1);

    // Leaving asks. Without saving, the scene is back and nothing happened.
    let back = robot.spot("leave prefab").unwrap();
    robot.click(back);
    let Some(Dialog::Unsaved(next)) = robot.workspace().dialog.take() else {
        panic!("nobody was asked");
    };
    assert_eq!(next, Next::Back);
    robot.workspace().go_without_saving(next);
    robot.wait(1);
    assert!(robot.workspace().prefab().is_none());
    assert!(robot.workspace().document.is_same(&scene));

    // Double-clicking the file opens it too. Saving with the bar's button
    // stays in the prefab.
    robot.workspace().content.folder = Some(real_runtime::AssetKind::Prefab);
    // Long after the last click, or these would count as three.
    robot.wait(60);
    let tile = robot.spot(&format!("asset {BALL}")).unwrap();
    robot.click(tile);
    robot.click(tile);
    robot.wait(2);
    assert_eq!(robot.workspace().open_name(), BALL);
    robot.workspace().run(Action::Create("Cube", None));
    robot.wait(2);
    let save = robot.spot("save prefab").unwrap();
    robot.click(save);
    assert!(!robot.workspace().is_changed());
    assert_eq!(robot.workspace().open_name(), BALL);
    let back = robot.spot("leave prefab").unwrap();
    robot.click(back);
    robot.wait(1);
    assert!(robot.workspace().document.is_same(&scene));
    let text = std::fs::read_to_string(folder.0.join(BALL)).unwrap();
    assert!(text.contains("Cube"), "{text}");
}

#[test]
fn closing_asks_about_the_prefab_and_then_about_the_scene() {
    let folder = Folder::new("prefab_close");
    let mut robot = with_a_prefab(&folder);
    robot.workspace().run(Action::Create("Sphere", None));
    robot.wait(1);
    robot.workspace().open_prefab(BALL).unwrap();
    robot.workspace().run(Action::Create("Cube", None));
    robot.wait(1);
    assert!(robot.editor.title().contains('*'));
    robot.editor.close();
    let Some(Dialog::Unsaved(next)) = robot.workspace().dialog.take() else {
        panic!("not asked about the prefab");
    };
    assert_eq!(robot.workspace().open_name(), BALL);
    robot.workspace().go_without_saving(next);
    let Some(Dialog::Unsaved(next)) = robot.workspace().dialog.take() else {
        panic!("not asked about the scene");
    };
    assert!(robot.workspace().prefab().is_none() && !robot.editor.quit);
    robot.workspace().go_without_saving(next);
    robot.wait(1);
    assert!(robot.editor.quit);
}

#[test]
fn unsaved_work_on_a_prefab_and_its_scene_can_be_recovered() {
    let folder = Folder::new("prefab_recover");
    let mut robot = with_a_prefab(&folder);
    robot.workspace().run(Action::Create("Sphere", None));
    robot.wait(1);
    robot.workspace().open_prefab(BALL).unwrap();
    robot.workspace().run(Action::Create("Cube", None));
    robot.wait(1);
    robot.workspace().write_recovery();

    // As after a crash.
    robot.editor.open(&folder.0);
    robot.wait(1);
    let workspace = robot.workspace();
    let Some(Dialog::Recover(recovery)) = workspace.dialog.take() else {
        panic!("nothing to recover");
    };
    workspace.recover(*recovery);
    robot.wait(1);
    let workspace = robot.workspace();
    assert_eq!(workspace.open_name(), BALL);
    assert!(find_by_name(&workspace.document, "Cube").is_some());
    assert!(workspace.is_changed());
    // Saving the prefab keeps the copy of the scene, which is not saved yet.
    assert!(workspace.save());
    let recovery = folder.0.join(".editor/recovery.ron");
    assert!(recovery.exists());
    workspace.go(Next::Back);
    assert!(find_by_name(&workspace.document, "Sphere").is_some());
    assert!(workspace.save());
    assert!(!recovery.exists());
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
    // High enough to click everything on the page without scrolling.
    robot.size.1 = 1500;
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
        (recipe.camera, recipe.default_camera, recipe.angle),
        (
            Some(Camera::Both),
            Some(Camera::ThirdPerson),
            Some(Angle::Free)
        )
    );
    click(&mut robot, "default First person");
    let first = robot.editor.hub.recipe.first_camera();
    assert_eq!(first, Some(Camera::FirstPerson));
    click(&mut robot, "default Third person");
    // A kart cannot be seen from the side: the click changes nothing.
    click(&mut robot, "angle Sidescroller");
    assert_eq!(robot.editor.hub.recipe, recipe);
    click(&mut robot, "angle Isometric");
    click(&mut robot, "camera Third person");
    assert_eq!(robot.editor.hub.recipe.default_camera, None);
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

#[test]
fn points_of_a_path_are_moved_added_and_deleted_with_the_mouse() {
    let folder = Folder::new("paths");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    robot.workspace().run(Action::Create("Footpath", None));
    robot.wait(2);
    let id = robot.workspace().selection[0];
    let points = |robot: &mut Robot| {
        let node = robot.workspace().document.get(id).unwrap();
        let text = &node.components["Pathway"];
        text.into_rust::<real_paths::Pathway>().unwrap().points
    };
    let places = |robot: &mut Robot| {
        let workspace = robot.workspace();
        let entity = workspace.live.entity(id).unwrap();
        let places = real_paths::places(&workspace.live.app.world, entity).unwrap();
        let screen = workspace.camera.screen(workspace.view_rect);
        let seen = |all: &[Vec3]| {
            let all = all.iter().map(|place| screen.project(*place).unwrap());
            all.collect::<Vec<_>>()
        };
        (seen(&places.points), seen(&places.between))
    };
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.0, -0.9);
    camera.look_at(Vec3::ZERO, 16.0);
    robot.wait(1);
    let before = points(&mut robot);
    let from = places(&mut robot).0[2];
    robot.drag(from, from + egui::vec2(0.0, 60.0));
    let moved = points(&mut robot);
    assert_eq!(moved.len(), before.len());
    assert!(moved[2].z > before[2].z + 0.5, "{moved:?}");
    assert_eq!(moved[1], before[1]);

    // A plus between two points makes a new one.
    let from = places(&mut robot).1[0];
    robot.drag(from, from + egui::vec2(0.0, -50.0));
    let more = points(&mut robot);
    assert_eq!(more.len(), before.len() + 1);
    assert_eq!((more[0], more[2]), (moved[0], moved[1]));

    // Delete takes away the point and not the path. Each step can be undone.
    let workspace = robot.workspace();
    assert!(workspace.delete_path_point());
    robot.wait(1);
    assert_eq!(points(&mut robot), moved);
    assert_eq!(robot.workspace().selection, [id]);
    robot.workspace().undo();
    robot.workspace().undo();
    robot.workspace().undo();
    robot.wait(1);
    assert_eq!(points(&mut robot), before);
}

#[test]
fn points_of_a_geometry_curve_are_moved_raised_added_and_deleted_with_the_mouse() {
    use real_geometry::from_markdown;
    let folder = Folder::new("curves");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let steps = "## Variables\n- where: curve = [[-3, 0, 0], [0, 0, 0], [3, 0, 0]], shown\n\
        - secret: curve = [[0, 0, 0], [0, 5, 0]]\n\n## Steps\n- result(shape: tube(curve: where))";
    let name = "models/pipe.geometry.ron";
    let graph = from_markdown(steps).unwrap().graph;
    let workspace = robot.workspace();
    workspace.project.write(name, graph.write()).unwrap();
    workspace.refresh();
    let kind = real_runtime::AssetKind::Geometry;
    workspace.drop_asset(kind, name, Vec3::new(1.0, 0.5, 0.0), None);
    robot.wait(2);
    let id = robot.workspace().selection[0];
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.0, -0.7);
    camera.look_at(Vec3::ZERO, 3.5);
    robot.wait(1);
    let points = |robot: &mut Robot| {
        let curves = robot.workspace().geometry_curves(id);
        assert_eq!(curves.len(), 1, "the other one is not shown");
        curves[0].1.points.clone()
    };
    let seen = |robot: &mut Robot, local: Vec3| {
        let workspace = robot.workspace();
        let at = workspace.document.world_matrix(id).transform_point3(local);
        let screen = workspace.camera.screen(workspace.view_rect);
        (screen.project(at).unwrap(), screen.unit_at(at))
    };
    let before = points(&mut robot);

    // Dragged, a point keeps its height.
    let (from, _) = seen(&mut robot, before[1]);
    robot.drag(from, from + egui::vec2(40.0, 60.0));
    let moved = points(&mut robot);
    assert!(moved[1].z > 0.5 && moved[1].x > 0.2, "{moved:?}");
    assert!(moved[1].y.abs() < 1e-3, "{moved:?}");
    assert_eq!((moved[0], moved[2]), (before[0], before[2]));

    // Now it has arrows. The one upwards raises only this point.
    assert!(robot.workspace().path_points.has_arrows());
    let (_, unit) = seen(&mut robot, moved[1]);
    let (arrow, _) = seen(&mut robot, moved[1] + Vec3::Y * unit * 60.0);
    robot.drag(arrow, arrow + egui::vec2(0.0, -50.0));
    let raised = points(&mut robot);
    assert!(raised[1].y > 0.5, "{raised:?}");
    assert!((raised[1] - moved[1]).with_y(0.0).length() < 1e-3);
    let place = robot.workspace().document.get(id).unwrap();
    let place = place.transform().unwrap().translation;
    assert_eq!(place, Vec3::new(1.0, 0.5, 0.0), "the object stays");

    // A plus beyond the end, and one between two points.
    let (plus, _) = seen(&mut robot, raised[2] + (raised[2] - raised[1]) * 0.5);
    robot.drag(plus, plus + egui::vec2(20.0, 0.0));
    let longer = points(&mut robot);
    assert_eq!(longer.len(), 4);
    assert_eq!(longer[..3], raised[..]);
    let (plus, _) = seen(&mut robot, longer[0].midpoint(longer[1]));
    robot.drag(plus, plus + egui::vec2(0.0, 20.0));
    let more = points(&mut robot);
    assert_eq!((more.len(), more[0], more[2]), (5, longer[0], longer[1]));

    // Delete keeps two points, and never takes the object.
    let (last, _) = seen(&mut robot, more[4]);
    robot.click(last);
    for left in [4, 3, 2, 2, 2] {
        robot.press(egui::Key::Delete, egui::Modifiers::NONE);
        robot.wait(1);
        assert_eq!(points(&mut robot), more[..left]);
    }
    robot.workspace().undo();
    robot.wait(1);
    assert_eq!(points(&mut robot), more[..3]);

    robot.press(egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!robot.workspace().path_points.has_arrows());
    assert_eq!(robot.workspace().selection, [id]);
}

/// A graph is dragged into the scene, selected by its picture and shown while
/// playing. When its file changes, the model does too.
#[test]
fn geometry_nodes_are_placed_selected_and_played() {
    use real_geometry::from_markdown;
    let folder = Folder::new("geometry");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let name = "models/wall.geometry.ron";
    let write = |robot: &mut Robot, height: f32| {
        let steps = format!("## Steps\n- result(shape: box(size: [6, {height}, 1]))");
        let graph = from_markdown(&steps).unwrap().graph;
        let workspace = robot.workspace();
        workspace.project.write(name, graph.write()).unwrap();
        workspace.refresh();
        workspace.collect_names();
    };
    write(&mut robot, 4.0);
    assert_eq!(robot.workspace().names.geometry, [name]);
    let kind = real_runtime::AssetKind::Geometry;
    let at = Vec3::new(0.0, 20.0, 0.0);
    robot.workspace().drop_asset(kind, name, at, None);
    robot.wait(1);
    let wall = robot.workspace().selection[0];
    let tall = |live: &crate::live::Live| {
        let world = &live.app.world;
        let parts = world.get::<Children>(live.entity(wall).unwrap());
        let part = parts.unwrap()[0];
        let mesh = world.get::<MeshRenderer>(part).unwrap().mesh;
        let mesh = world.resource::<Assets<Mesh>>().get(mesh).unwrap();
        let tops = mesh.vertices.iter().map(|vertex| vertex.position[1]);
        tops.fold(0.0, f32::max) * 2.0
    };
    assert_eq!(tall(&robot.workspace().live), 4.0);

    robot.workspace().run(Action::Focus);
    robot.workspace().selection.clear();
    robot.wait(2);
    let center = robot.workspace().view_rect.center();
    robot.click(center);
    assert_eq!(robot.workspace().selection, [wall]);

    robot.workspace().start();
    robot.wait(2);
    let play = robot.workspace().play.as_ref().unwrap();
    assert_eq!(tall(&play.live), 4.0);
    robot.workspace().stop();

    // Longer, so that the time of the file is another one too.
    write(&mut robot, 12.5);
    let started = std::time::Instant::now();
    while tall(&robot.workspace().live) != 12.5 {
        assert!(started.elapsed().as_secs() < 20, "it never came");
        robot.wait(1);
    }
}

/// The fields of a graph: only what differs from the file is stored.
#[test]
fn values_of_geometry_nodes_are_set_with_the_mouse() {
    use real_geometry::{from_markdown, Property};
    use real_runtime::GeometryNodes;
    let folder = Folder::new("values");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let steps = "## Variables\n- high: number = 2, shown\n- hidden: number = 1\n\
        - where: curve = [[0, 0, 0], [2, 0, 0]], shown\n\n## Steps\n\
        - result(shape: box(size: [hidden, high, 1]))";
    let name = "models/wall.geometry.ron";
    let graph = from_markdown(steps).unwrap().graph;
    let workspace = robot.workspace();
    workspace.project.write(name, graph.write()).unwrap();
    workspace.refresh();
    let kind = real_runtime::AssetKind::Geometry;
    workspace.drop_asset(kind, name, Vec3::ZERO, None);
    robot.wait(3);
    let wall = robot.workspace().selection[0];
    let settings = |robot: &mut Robot| {
        let node = robot.workspace().document.get(wall).unwrap();
        let nodes = node.components["GeometryNodes"].into_rust::<GeometryNodes>();
        nodes.unwrap().settings
    };
    // Looking at it changes nothing.
    assert!(settings(&mut robot).is_empty());
    assert!(robot.spot("value hidden").is_err());

    let high = robot.spot("value high").unwrap();
    robot.drag(high, high + vec2(40.0, 0.0));
    let own = settings(&mut robot);
    assert!(matches!(own["high"], Property::Number(high) if high > 2.0));
    assert_eq!(own.len(), 1);

    let add = robot.spot("add to where").unwrap();
    robot.click(add);
    let around = robot.spot("close where").unwrap();
    robot.click(around);
    let points = |robot: &mut Robot| match &settings(robot)["where"] {
        Property::Curve(curve) => (curve.points.clone(), curve.closed),
        other => panic!("{other:?}"),
    };
    let more = vec![Vec3::ZERO, Vec3::X * 2.0, Vec3::X * 4.0];
    assert_eq!(points(&mut robot), (more, true));
    let first = robot.spot("remove where 0").unwrap();
    robot.click(first);
    let fewer = vec![Vec3::X * 2.0, Vec3::X * 4.0];
    assert_eq!(points(&mut robot), (fewer.clone(), true));
    // Two have to stay.
    let first = robot.spot("remove where 0").unwrap();
    robot.click(first);
    assert_eq!(points(&mut robot), (fewer, true));

    for name in ["high", "where"] {
        let back = robot.spot(&format!("reset {name}")).unwrap();
        robot.click(back);
    }
    robot.wait(1);
    assert!(settings(&mut robot).is_empty());
    robot.workspace().undo();
    robot.wait(1);
    assert_eq!(settings(&mut robot).len(), 1);
}

#[test]
fn ground_is_shaped_with_a_brush_and_saved() {
    use real_terrain::Tool as Way;
    let folder = Folder::new("ground");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    // In place of the island that a new project has.
    let (island, _) = robot.workspace().grounds()[0].clone();
    robot.workspace().selection = vec![island];
    robot.workspace().run(Action::Delete);
    robot.workspace().run(Action::Create("Hills", None));
    robot.wait(2);
    let workspace = robot.workspace();
    let (_, name) = workspace.grounds()[0].clone();
    assert_eq!(name, "terrain/Hills.terrain");
    assert!(workspace.save());
    assert!(!workspace.is_changed());
    let before = workspace.volume(&name).unwrap();
    let size = || std::fs::metadata(folder.0.join(&name)).unwrap().len();
    assert!(size() < 400_000, "{}", size());

    // A stroke with the mouse digs, and one undo takes all of it back.
    workspace.tool = crate::gizmo::Tool::Shape;
    workspace.brush.way = Way::Dig;
    let selected = workspace.selection.clone();
    let middle = workspace.view_rect.center();
    robot.drag(middle, middle + egui::vec2(80.0, 10.0));
    let workspace = robot.workspace();
    let dug = workspace.volume(&name).unwrap();
    assert!(*dug != *before && workspace.is_changed());
    assert_eq!(workspace.selection, selected);
    workspace.undo();
    assert!(*workspace.volume(&name).unwrap() == *before && !workspace.is_changed());
    workspace.redo();
    assert!(*workspace.volume(&name).unwrap() == *dug);
    assert!(workspace.save());

    // The game digs in a copy.
    workspace.start();
    robot.wait(3);
    let world = &mut robot.workspace().shown().app.world;
    let ball = real_terrain::Form::Ball {
        at: Vec3::ZERO,
        radius: 4.0,
    };
    assert!(real_terrain::dig(world, &ball, 0.0) > 1.0);
    robot.workspace().stop();
    robot.wait(1);
    assert!(!robot.workspace().is_changed());

    let mut robot = Robot::new(|_| {}, None);
    robot.editor.open(&folder.0);
    robot.wait(1);
    let workspace = robot.workspace();
    assert!(*workspace.volume(&name).unwrap() == *dug);
    // What comes with the engine is copied before it is changed.
    let id = workspace.document.duplicate(&[workspace.grounds()[0].0])[0];
    workspace.set_name(id, "Terrain", "ground", real_runtime::BUILTIN_TERRAIN);
    let own = workspace.own_ground(id).unwrap();
    assert_eq!(own, "terrain/Hills 2.terrain");
}

#[test]
fn tiles_are_painted_undone_saved_and_renamed() {
    use crate::tiles::Way;
    use real_engine::glam::IVec2;
    let folder = Folder::new("tiles");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(true));
    robot.wait(1);
    robot.workspace().run(Action::Create("Tilemap", None));
    robot.wait(2);
    let at = |workspace: &crate::workspace::Workspace, x: i32, y: i32| {
        let (_, name) = workspace.painted_tilemap().unwrap();
        let map = &workspace.document.levels.maps[&name];
        let layer = map.layer("Ground").unwrap();
        map.say(map.layers[layer].get(IVec2::new(x, y)))
    };
    // A stroke is one step for undo, and leaves no gaps.
    let (from, to) = (robot.tile(-3, -2).unwrap(), robot.tile(9, 1).unwrap());
    robot.drag(from, to);
    let workspace = robot.workspace();
    let count = |workspace: &crate::workspace::Workspace| {
        let (_, name) = workspace.painted_tilemap().unwrap();
        let map = &workspace.document.levels.maps[&name];
        map.layers.iter().map(|layer| layer.count()).sum::<usize>()
    };
    assert_eq!(count(workspace), 13);
    workspace.undo();
    assert_eq!(count(workspace), 0);
    workspace.redo();
    assert_eq!(count(workspace), 13);

    // A rectangle shows nothing before the button is let go.
    workspace.tiles.way = Way::Rectangle;
    workspace.tiles.tile = "stone".into();
    let (from, to) = (robot.tile(-3, -3).unwrap(), robot.tile(9, 3).unwrap());
    robot.point(from);
    robot.button(true);
    robot.point(to);
    assert_eq!(count(robot.workspace()), 13);
    robot.button(false);
    robot.wait(1);
    assert_eq!(count(robot.workspace()), 13 * 7);
    // A room inside of it, filled again.
    robot.workspace().tiles.way = Way::Eraser;
    robot.workspace().tiles.wide = 3;
    let middle = robot.tile(0, 0).unwrap();
    robot.click(middle);
    assert_eq!(count(robot.workspace()), 13 * 7 - 9);
    robot.workspace().tiles.way = Way::Fill;
    robot.workspace().tiles.tile = "brick".into();
    robot.workspace().tiles.turn = real_tiles::Turn::default().mirror();
    robot.click(middle);
    assert_eq!(
        at(robot.workspace(), 1, 1).as_deref(),
        Some("brick, mirrored")
    );
    assert_eq!(at(robot.workspace(), 2, 1).as_deref(), Some("stone"));
    robot.workspace().tiles.choose(Way::Pick);
    let stone = robot.tile(5, 1).unwrap();
    robot.click(stone);
    let workspace = robot.workspace();
    assert_eq!(
        (workspace.tiles.tile.as_str(), workspace.tiles.way),
        ("stone", Way::Fill)
    );

    // Saving keeps what undo goes back to.
    assert!(workspace.is_changed() && workspace.save());
    robot.wait(1);
    let workspace = robot.workspace();
    assert!(!workspace.is_changed());
    let (id, name) = workspace.painted_tilemap().unwrap();
    assert_eq!(name, "levels/level 2.tilemap.ron");
    workspace.undo();
    assert_eq!(at(workspace, 0, 0), None);
    workspace.redo();
    assert!(!workspace.is_changed());

    // Another program changes the file.
    let file = folder.0.join(&name);
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, text.replace("\"brick, mirrored\"", "\"crate\"")).unwrap();
    workspace.stamps.remove(&name);
    workspace.refresh();
    assert_eq!(at(workspace, 0, 0).as_deref(), Some("crate"));

    let set = crate::tiles::MEADOW;
    workspace.rename_tile(set, "crate", "wooden box").unwrap();
    assert_eq!(at(workspace, 0, 0).as_deref(), Some("wooden box"));
    assert!(workspace.rename_tile(set, "stone", "a, b").is_err());
    assert!(workspace.save());

    // The game breaks tiles of its own copy.
    workspace.start();
    robot.wait(3);
    let world = &mut robot.workspace().shown().app.world;
    let place = Vec3::new(0.5, 0.5, 0.0);
    assert!(real_tiles::is_solid(world, place));
    assert_eq!(real_tiles::remove(world, place, 0.0, None), Ok(1));
    robot.workspace().stop();
    robot.wait(1);
    let workspace = robot.workspace();
    assert!(!workspace.is_changed());
    assert_eq!(at(workspace, 0, 0).as_deref(), Some("wooden box"));

    // Unsaved tiles are kept if the editor crashes.
    workspace.edit_map(id, |map| map.layers.truncate(1));
    workspace.commit();
    workspace.write_recovery();
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.open(&folder.0);
    robot.wait(1);
    let workspace = robot.workspace();
    assert_eq!(workspace.document.levels.maps[&name].layers.len(), 3);
    let Some(crate::workspace::Dialog::Recover(recovery)) = workspace.dialog.take() else {
        panic!("nothing to recover");
    };
    workspace.recover(*recovery);
    assert_eq!(workspace.document.levels.maps[&name].layers.len(), 1);
}

#[test]
fn parts_of_the_interface_are_placed_undone_and_put_into_lists() {
    let folder = Folder::new("parts");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let count = |robot: &mut Robot| robot.workspace().document.ids().len();
    let before = count(&mut robot);
    // Every one of them opens, and is on the screen.
    for part in real_runtime::parts() {
        let id = robot.workspace().place_part(part.name, None, None);
        let id = id.unwrap_or_else(|| panic!("{} is not there", part.name));
        robot.wait(2);
        let area = robot.workspace().element_area(id);
        assert!(
            area.is_some_and(|area| area.size.min_element() > 0.0),
            "{}",
            part.name
        );
        assert_eq!(
            count(&mut robot),
            before + part.objects.len(),
            "{}",
            part.name
        );
        robot.workspace().undo();
        robot.wait(1);
        assert_eq!(count(&mut robot), before, "{} is undone", part.name);
    }

    // Dropped onto something in a list, it belongs to the list.
    let list = robot.workspace().place_part("Panel", None, None);
    let workspace = robot.workspace();
    assert_eq!(workspace.list_around(list), list, "a panel is a list");
    workspace.drop_part("Slider", Vec2::ZERO, list);
    let slider = workspace.selection[0];
    assert_eq!(workspace.document.get(slider).unwrap().parent, list);
    // A window is in front of everything, whatever it was dropped onto.
    workspace.drop_part("Dialog", Vec2::ZERO, Some(slider));
    let dialog = workspace.selection[0];
    assert_eq!(workspace.document.get(dialog).unwrap().parent, None);

    // The theme changes everything at once and is kept.
    let candy = real_runtime::ThemeFile::ready_made("Candy").unwrap();
    robot.workspace().set_theme(candy.clone());
    robot.wait(2);
    let project = real_runtime::Project::load(&folder.0).unwrap();
    assert!(project.settings.theme == candy);
}

/// With the eye of a row, the eye in the Inspector, and the menu.
#[test]
fn objects_can_be_switched_off() {
    let folder = Folder::new("off");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(1);
    let workspace = robot.workspace();
    workspace.run(Action::Create("Cube", None));
    let cube = workspace.selection[0];
    workspace
        .document
        .edit(cube, |node| node.name = "Block".into());
    let shown = |robot: &mut Robot| {
        let live = robot.workspace().shown();
        let entity = live.entity(cube).unwrap();
        !real_scene::is_resting(&live.app.world, entity)
    };
    // The list shows the new row.
    robot.wait(3);
    let row = robot.spot("row Block").unwrap();
    robot.point(row);
    let eye = robot.spot("eye Block").unwrap();
    robot.click(eye);
    robot.wait(1);
    assert!(robot.workspace().document.get(cube).unwrap().is_off());
    assert!(!shown(&mut robot));
    let eye = robot.spot("eye").unwrap();
    robot.click(eye);
    robot.wait(1);
    assert!(shown(&mut robot));
    robot.workspace().run(Action::Switch(cube));
    robot.wait(1);
    assert!(!shown(&mut robot));
    robot.workspace().undo();
    robot.wait(1);
    assert!(shown(&mut robot));
}

/// Flat scenes show the interface where players see it, and it is moved there too.
#[test]
fn interfaces_show_in_flat_scenes() {
    let folder = Folder::new("interface-scene");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(true));
    robot.wait(1);
    robot.workspace().run(Action::Create("Button", None));
    let button = robot.workspace().selection[0];
    robot.workspace().selection.clear();
    robot.workspace().show = Some(crate::workspace::Tab::Scene);
    robot.wait(3);
    assert!(!robot.workspace().interface_quads((800, 600)).is_empty());
    let view = robot.workspace().view_rect;
    let frame = robot.workspace().interface_frame(view).unwrap();
    robot.click(frame.center());
    assert_eq!(robot.workspace().selection, [button]);
    robot.drag(frame.center(), frame.center() + vec2(40.0, 20.0));
    let scale = frame.size().min_elem() / real_ui::UNITS;
    let moved = robot.workspace().element(button).unwrap().position * scale;
    assert!((moved - Vec2::new(40.0, 20.0)).length() < 2.0, "{moved}");

    // Looking around takes it along, and the button in the toolbar hides it.
    robot.workspace().run(Action::Focus);
    robot.wait(2);
    assert_ne!(robot.workspace().interface_frame(view).unwrap(), frame);
    let toggle = robot.spot("interface").unwrap();
    robot.click(toggle);
    assert!(robot.workspace().interface_quads((800, 600)).is_empty());
}

#[test]
fn a_tab_fills_the_window_and_the_screen() {
    use crate::alone::Room;
    use egui::{Key, Modifiers};
    let folder = Folder::new("room");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(3);
    let before = robot.workspace().view_rect;
    let button = robot.spot("fill Scene").unwrap();
    robot.click(button);
    robot.wait(2);
    let filled = robot.workspace().view_rect;
    assert!(filled.width() > before.width() * 1.3);
    robot.press(Key::F11, Modifiers::NONE);
    assert_eq!(robot.workspace().alone.room, Room::Screen);
    assert!(robot.workspace().view_rect.height() > filled.height());

    // The game takes the whole screen over and gives it back.
    robot.press(Key::P, Modifiers::COMMAND);
    robot.wait(2);
    let size = vec2(robot.size.0 as f32, robot.size.1 as f32);
    assert_eq!(robot.workspace().game_rect.size(), size);
    robot.press(Key::Escape, Modifiers::NONE);
    assert_eq!(robot.workspace().alone.room, Room::Screen);
    robot.press(Key::Escape, Modifiers::NONE);
    assert_eq!(robot.workspace().alone.room, Room::Window);
    robot.press(Key::F11, Modifiers::SHIFT);
    assert_eq!(robot.workspace().alone.room, Room::Panel);
    robot.workspace().stop();
    robot.wait(3);
    assert_eq!(robot.workspace().alone.room, Room::Panel);
    assert_eq!(robot.workspace().view_rect, before);

    let tab = robot.spot("tab Scene").unwrap();
    robot.wait(60);
    robot.point(tab);
    for _ in 0..2 {
        robot.button(true);
        robot.button(false);
    }
    robot.wait(2);
    assert_eq!(robot.workspace().alone.room, Room::Window);
}

#[test]
fn a_playing_game_turns_the_whole_screen_on_and_off() {
    use crate::alone::Room;
    use egui::{Key, Modifiers};
    use real_engine::prelude::WindowState;
    let folder = Folder::new("game_screen");
    let mut robot = Robot::new(|_| {}, None);
    robot.editor.create(&folder.0, &empty(false));
    robot.wait(3);
    robot.press(Key::P, Modifiers::COMMAND);
    robot.wait(2);
    fn state(robot: &mut Robot) -> real_engine::prelude::Mut<'_, WindowState> {
        let play = robot.workspace().play.as_mut().unwrap();
        play.live.app.world.resource_mut::<WindowState>()
    }
    // As a script does it while the game runs.
    let wish = |robot: &mut Robot, full: bool| {
        let play = robot.workspace().play.as_mut().unwrap();
        play.live.app.add_systems(
            real_engine::prelude::Stage::Update,
            move |mut state: real_engine::prelude::ResMut<WindowState>, mut done: Local<bool>| {
                if !std::mem::replace(&mut *done, true) {
                    state.fullscreen = full;
                }
            },
        );
        robot.wait(2);
    };
    wish(&mut robot, true);
    assert_eq!(robot.workspace().alone.room, Room::Screen);
    // The script knows when the user leaves it, and does not bring it back.
    robot.press(Key::F11, Modifiers::NONE);
    robot.wait(2);
    assert_eq!(robot.workspace().alone.room, Room::Panel);
    assert!(!state(&mut robot).fullscreen);
    robot.press(Key::F11, Modifiers::NONE);
    robot.wait(2);
    assert!(state(&mut robot).fullscreen);
    wish(&mut robot, false);
    assert_eq!(robot.workspace().alone.room, Room::Panel);
}
