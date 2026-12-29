//! Makes sprites in a real project, on an editor without a window. The
//! pictures need a graphics card; without one, the tests end early.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};

use super::{first_take, State};
use crate::assistant::{call, Outcome};
use crate::pictures::Robot;
use crate::templates::{Game, Kind, Recipe};

const FILE: &str = "sprites/hero.sprite.ron";

struct Test {
    robot: Robot,
    folder: PathBuf,
}

impl Drop for Test {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
    }
}

impl Test {
    fn new(name: &str) -> Self {
        let folder = format!("real_sprites_{}_{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let mut robot = Robot::new(|_| {}, None);
        let recipe = Recipe::new("Sprites", Kind::TwoD, Game::Empty);
        robot.editor.create(&folder, &recipe);
        robot.wait(2);
        let mut test = Self { robot, folder };
        test.write("models/hero.glb", &crate::kinds::figure_file());
        test
    }

    fn write(&mut self, name: &str, bytes: &[u8]) {
        let workspace = self.robot.workspace();
        workspace.project.write(name, bytes).unwrap();
        // Two writes within one tick of the clock look like one.
        workspace.stamps.remove(name);
        workspace.refresh();
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        let state = &mut Default::default();
        match call(&mut self.robot.editor, state, name, &arguments)? {
            Outcome::Done(text) | Outcome::Shown(_, text) => Ok(text),
            _ => panic!("{name} answers with something else"),
        }
    }

    fn state(&mut self) -> State {
        self.robot.workspace().refresh();
        self.robot.workspace().sprite_state(FILE).unwrap().clone()
    }

    fn is_there(&self, name: &str) -> bool {
        self.folder.join(name).is_file()
    }
}

#[test]
fn animations_that_end_do_not_repeat() {
    assert!(first_take("Run", 0.8).looping);
    assert!(!first_take("Jump_Start", 0.4).looping);
    assert_eq!(first_take("Run", 0.8).pictures, 8);
    assert_eq!(first_take("Long", 9.0).pictures, 12);
}

#[test]
fn a_sprite_follows_its_model_and_spares_the_work_of_others() {
    let mut test = Test::new("follow");
    let problem = test.tool("sprite_set", json!({ "sprite": "hero" }));
    assert!(problem.unwrap_err().contains("model"));
    let wrong = json!({ "sprite": "hero", "model": "hero", "change": "(hight: 2.0)" });
    assert!(test
        .tool("sprite_set", wrong)
        .unwrap_err()
        .contains("hight"));
    let show = r#"(turn: -90.0, show: Animations([(animation: "Idle", pictures: 2), (animation: "Run", name: "run", pictures: 4)]))"#;
    let set = json!({ "sprite": "hero", "model": "hero", "change": show, "make": false });
    test.tool("sprite_set", set).unwrap();
    assert_eq!(test.state(), State::New);

    let made = match test.tool("sprite_make", json!({ "sprite": "hero" })) {
        Ok(made) => made,
        Err(problem) if problem.contains("graphics") => return println!("skipped: {problem}"),
        Err(problem) => panic!("{problem}"),
    };
    assert!(made.contains("run (4)"), "{made}");
    assert_eq!(test.state(), State::Fresh);
    for end in ["", "_normal", "_pixel", "_pixel_normal"] {
        assert!(test.is_there(&format!("images/hero{end}.png")), "{end}");
    }
    let workspace = test.robot.workspace();
    let id = workspace.place_sprite(FILE, None).unwrap();
    test.robot.wait(2);
    assert!(test.robot.workspace().document.get(id).is_some());

    // Never into the prefab it is itself.
    let workspace = test.robot.workspace();
    workspace.open_prefab(&super::prefab_of(FILE)).unwrap();
    assert!(workspace.place_sprite(FILE, None).is_none());
    workspace.close_prefab();

    // What somebody added to the prefab stays.
    let prefab = test.folder.join("sprites/hero.prefab.ron");
    let text = std::fs::read_to_string(&prefab).unwrap();
    assert!(text.contains("\"run\""), "{text}");
    let changed = text.replace("\"Sprite\"", "\"Light2d\": (), \"Sprite\"");
    let changed = match changed == text {
        true => text.replace("Sprite:", "Light2d: (), Sprite:"),
        false => changed,
    };
    std::fs::write(&prefab, changed).unwrap();

    // Another model, and the recipe takes care of itself.
    let itself =
        json!({ "sprite": "hero", "change": "(by_itself: true, show: Still, looks: PixelArt)" });
    test.tool("sprite_set", itself).unwrap();
    assert!(
        !test.is_there("images/hero.png"),
        "nothing needs it any more"
    );
    assert!(test.is_there("images/hero_pixel.png"));
    let text = std::fs::read_to_string(&prefab).unwrap();
    assert!(
        text.contains("Light2d") && text.contains("hero_pixel.png"),
        "{text}"
    );
    assert!(!text.contains("SpriteAnimation"), "{text}");
    let before = std::fs::read(test.folder.join("images/hero_pixel.png")).unwrap();
    test.write("models/hero.glb", &crate::kinds::crate_file(false));
    assert_eq!(
        test.robot.workspace().sprite_state(FILE),
        Some(&State::Outdated)
    );
    for _ in 0..600 {
        test.robot.wait(1);
        if test.robot.workspace().sprite_state(FILE) == Some(&State::Fresh) {
            break;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(test.state(), State::Fresh);
    let after = std::fs::read(test.folder.join("images/hero_pixel.png")).unwrap();
    assert!(before != after);

    // Somebody painted on it.
    let painted = image::RgbaImage::from_pixel(2, 2, image::Rgba([255, 0, 0, 255]));
    painted
        .save(test.folder.join("images/hero_pixel.png"))
        .unwrap();
    let change = json!({ "sprite": "hero", "change": "(by_itself: false, turn: 45.0)" });
    let problem = test.tool("sprite_set", change).unwrap_err();
    assert!(
        problem.contains("images/hero_pixel.png would be"),
        "{problem}"
    );
    let there = image::open(test.folder.join("images/hero_pixel.png")).unwrap();
    assert_eq!(there.width(), 2);
    test.tool("sprite_make", json!({ "sprite": "hero", "replace": true }))
        .unwrap();
    assert_eq!(test.state(), State::Fresh);

    // The game only gets the pictures.
    let project = test.robot.workspace().project.clone();
    let files = project.files();
    assert!(files
        .iter()
        .any(|(name, _)| name == "images/hero_pixel.png"));
    assert!(!files.iter().any(|(name, _)| name == FILE));
    assert_eq!(
        super::only_for_pictures(&project, &files),
        ["models/hero.glb"]
    );

    // Without its model, it says so.
    std::fs::remove_file(test.folder.join("models/hero.glb")).unwrap();
    assert!(matches!(test.state(), State::Broken(_)));
}

/// A truck of another size with something on it, a painted box and a figure,
/// each at a place of its own.
fn with_objects(test: &mut Test) {
    test.write("models/crate.glb", &crate::kinds::crate_file(false));
    test.write(
        "materials/paint.material.ron",
        b"(color: (0.8, 0.1, 0.1, 1.0))",
    );
    let objects = json!({ "objects": [
        { "name": "Group", "position": [2, 1, 0], "rotation": [0, 0, 90], "scale": [2, 2, 2] },
        { "kind": "Pickup", "name": "Truck", "position": [-6, 0.5, 0], "rotation": [0, -90, 0],
          "scale": [0.5, 0.5, 0.5], "components": { "RigidBody": "()", "AudioSource": "()" } },
        { "name": "Load", "parent": "Truck", "prefab": "models/crate.glb", "position": [0, 2, 1] },
        { "kind": "Cube", "name": "Chest", "position": [3, 2, 1],
          "components": { "MeshRenderer": "(mesh: \"cube\", material: \"materials/paint.material.ron\")" } },
        { "name": "Hero", "prefab": "models/hero.glb", "position": [5, 0, 0], "rotation": [0, 90, 0] },
        { "kind": "Cube", "name": "Tilted", "parent": "Group", "position": [1, 0, 0] },
        { "kind": "Panel", "name": "Badge" },
    ]});
    test.tool("objects_create", objects).unwrap();
    test.robot.wait(2);
}

fn id(test: &mut Test, name: &str) -> crate::document::Id {
    let document = &test.robot.workspace().document;
    crate::panels::find_by_name(document, name).unwrap()
}

#[test]
fn any_object_becomes_a_sprite_and_the_sprite_takes_its_place() {
    use real_engine::prelude::Vec3;
    let mut test = Test::new("objects");
    with_objects(&mut test);

    // A model as it is needs no copy, only how it is turned.
    let hero = id(&mut test, "Hero");
    let file = test.robot.workspace().sprite_of_object(hero, None).unwrap();
    assert_eq!(file, "sprites/Hero.sprite.ron");
    let known = |test: &mut Test, file: &str| {
        let known = &test.robot.workspace().known_sprites()[file];
        known.recipe.clone().unwrap()
    };
    let recipe = known(&mut test, &file);
    assert_eq!(recipe.model, "models/hero.glb");
    assert!((recipe.turn - 90.0).abs() < 0.1, "{}", recipe.turn);
    assert!(!test.is_there(&super::copy_of(&file)));
    // The same again opens what is there.
    let again = test.robot.workspace().sprite_of_object(hero, None);
    assert_eq!(again.unwrap(), file);

    // Everything else is copied, without what no picture shows.
    let truck = id(&mut test, "Truck");
    let set = json!({ "sprite": "Truck", "object": "Truck", "make": false });
    test.tool("sprite_set", set).unwrap();
    let file = "sprites/Truck.sprite.ron";
    let recipe = known(&mut test, file);
    assert_eq!(recipe.model, "sprites/Truck 3D.prefab.ron");
    assert!((recipe.turn + 90.0).abs() < 0.1, "{}", recipe.turn);
    let copy = std::fs::read_to_string(test.folder.join(&recipe.model)).unwrap();
    assert!(copy.contains("Load") && copy.contains("Car"), "{copy}");
    assert!(!copy.contains("RigidBody") && !copy.contains("AudioSource"));
    let again = test.robot.workspace().sprite_of_object(truck, None);
    assert_eq!(again.unwrap(), file);

    let badge = id(&mut test, "Badge");
    let problem = test.robot.workspace().sprite_of_object(badge, None);
    assert!(problem.unwrap_err().contains("interface"));
    let group = json!({ "sprite": "none", "model": "nothing" });
    assert!(test.tool("sprite_set", group).is_err());
    let wrong = json!({ "sprite": "wrong", "object": "Chest", "change": "(hight: 1.0)" });
    assert!(test.tool("sprite_set", wrong).is_err());
    assert!(!test.is_there("sprites/wrong.sprite.ron"));
    assert!(!test.is_there("sprites/wrong 3D.prefab.ron"));

    let place = json!({ "sprite": "Truck", "object": "Truck", "in_its_place": true,
        "change": "(pixels_per_meter: 48, pixel_art: (palette: Ready(\"PICO-8\"), dither: Checks))" });
    let said = match test.tool("sprite_set", place) {
        Ok(said) => said,
        Err(problem) if problem.contains("graphics") => return println!("skipped: {problem}"),
        Err(problem) => panic!("{problem}"),
    };
    assert!(
        said.contains("RigidBody") && said.contains("Undo"),
        "{said}"
    );
    test.robot.wait(2);
    let workspace = test.robot.workspace();
    let node = workspace.document.get(truck).unwrap().clone();
    assert_eq!(node.name, "Truck");
    assert_eq!(node.prefab.as_deref(), Some("sprites/Truck.prefab.ron"));
    assert!(node.components.contains_key("AudioSource"));
    assert!(!node.components.contains_key("RigidBody") && !node.components.contains_key("Car"));
    assert!(crate::panels::find_by_name(&workspace.document, "Load").is_none());
    let matrix = workspace.document.world_matrix(truck);
    let (scale, rotation, at) = matrix.to_scale_rotation_translation();
    assert!((scale - Vec3::ONE).length() < 1e-3 && rotation.w.abs() > 0.999);
    // Its wheels are where they were: its lower edge is at the height of the
    // object, with a small margin.
    let entity = workspace.live.entity(truck).unwrap();
    let world = &workspace.live.app.world;
    let bounds = workspace.picker.whole(world, entity).unwrap();
    let low = at.y + bounds.min.y;
    assert!((low - 0.5).abs() < 0.15, "{low}");
    assert!((at.x + 6.0).abs() < 0.6, "{at}");
    // A sprite is flat already.
    assert!(!workspace.can_be_flat(truck));
    assert!(workspace.sprite_of_object(truck, None).is_err());
    assert!(workspace.copy_again(file, truck).is_err());
    workspace.undo();
    test.robot.wait(2);
    let document = &test.robot.workspace().document;
    let node = document.get(truck).unwrap();
    assert!(node.components.contains_key("Car") && node.components.contains_key("RigidBody"));
    assert!(crate::panels::find_by_name(document, "Load").is_some());

    // Inside of something turned and large, it still faces the camera.
    let tilted = json!({ "sprite": "Tilted", "object": "Tilted", "in_its_place": true,
        "change": "(looks: Smooth, pixels_per_meter: 32)" });
    test.tool("sprite_set", tilted).unwrap();
    test.robot.wait(1);
    let tilted = id(&mut test, "Tilted");
    let matrix = test.robot.workspace().document.world_matrix(tilted);
    let (scale, rotation, at) = matrix.to_scale_rotation_translation();
    assert!((scale - Vec3::ONE).length() < 1e-3, "{scale}");
    assert!(rotation.w.abs() > 0.999, "{rotation}");
    assert!((at - Vec3::new(2.0, 3.0, 0.0)).length() < 0.05, "{at}");
}

#[test]
fn fake_3d_stays_turned_as_its_object_was() {
    use real_engine::prelude::SpriteViews;
    let mut test = Test::new("around");
    with_objects(&mut test);
    let truck = id(&mut test, "Truck");
    let before = test.robot.workspace().document.world_matrix(truck);
    let place = json!({ "sprite": "Truck", "object": "Truck", "in_its_place": true, "change":
        "(views: Some((sides: 4, heights: 2, highest: 45.0, mirrored: true)), pixels_per_meter: 32)" });
    match test.tool("sprite_set", place) {
        Ok(said) => assert!(said.contains("Fake 3D"), "{said}"),
        Err(problem) if problem.contains("graphics") => return println!("skipped: {problem}"),
        Err(problem) => panic!("{problem}"),
    }
    test.robot.wait(2);
    let recipe = &test.robot.workspace().known_sprites()["sprites/Truck.sprite.ron"];
    let recipe = recipe.recipe.clone().unwrap();
    assert_eq!((recipe.turn, recipe.shade), (0.0, 0.0));
    let workspace = test.robot.workspace();
    let after = workspace.document.world_matrix(truck);
    let turned = |matrix: real_engine::glam::Mat4| matrix.to_scale_rotation_translation().1;
    assert!(turned(before).dot(turned(after)).abs() > 0.9999, "{after}");
    assert!(before.w_axis.abs_diff_eq(after.w_axis, 1e-3), "{after}");
    let entity = workspace.live.entity(truck).unwrap();
    let views = *workspace.live.app.world.get::<SpriteViews>(entity).unwrap();
    // Three of the four sides, and the fourth is mirrored.
    assert_eq!((views.sides, views.heights, views.mirrored), (4, 2, true));
    assert!(
        views.columns * views.rows >= 6 && views.depth > 1.0,
        "{views:?}"
    );
    let picture = image::open(test.folder.join("images/Truck_normal.png")).unwrap();
    let depth: Vec<u8> = picture
        .to_rgba8()
        .pixels()
        .map(|pixel| pixel.0[3])
        .collect();
    assert!(depth.contains(&0) && depth.iter().any(|near| *near > 128));

    // What was chosen in the prefab stays, and without views it is a usual sprite again.
    let prefab = test.folder.join("sprites/Truck.prefab.ron");
    let text = std::fs::read_to_string(&prefab).unwrap();
    let hard = text.replace("blend:0.0", "blend:0.25");
    assert_ne!(hard, text);
    std::fs::write(&prefab, hard).unwrap();
    let wider = json!({ "sprite": "Truck", "change": "(pixels_per_meter: 40)" });
    test.tool("sprite_set", wider).unwrap();
    assert!(std::fs::read_to_string(&prefab)
        .unwrap()
        .contains("blend:0.25"));
    let flat = json!({ "sprite": "Truck", "change": "(views: None)" });
    test.tool("sprite_set", flat).unwrap();
    let text = std::fs::read_to_string(&prefab).unwrap();
    assert!(!text.contains("SpriteViews"), "{text}");
}

#[test]
fn in_3d_every_sprite_turns_to_the_camera() {
    let mut test = Test::new("standing");
    test.robot.workspace().project.settings.two_d = false;
    with_objects(&mut test);
    let small = "pixels_per_meter: 16, looks: Smooth";
    let mut made = |name: &str, change: &str| {
        let sprite = json!({ "sprite": name, "object": "Truck", "change": change });
        let said = test.tool("sprite_set", sprite);
        let file = test.folder.join(format!("sprites/{name}.prefab.ron"));
        said.map(|_| std::fs::read_to_string(file).unwrap())
    };
    match made("One", &format!("({small})")) {
        Ok(text) => assert!(text.contains("\"Standing\""), "{text}"),
        Err(problem) if problem.contains("graphics") => return println!("skipped: {problem}"),
        Err(problem) => panic!("{problem}"),
    }
    // Going softly between so few sides would bend it.
    let views = |sides: u32| format!("({small}, views: Some((sides: {sides}, heights: 1)))");
    let few = made("Around", &views(8)).unwrap();
    assert!(
        few.contains("blend:0.0") && few.contains("smooth:false"),
        "{few}"
    );
    let many = made("Around", &views(16)).unwrap();
    assert!(
        many.contains("blend:0.6") && many.contains("smooth:true"),
        "{many}"
    );
    let one = made("Around", "(views: None)").unwrap();
    assert!(one.contains("\"Standing\""), "{one}");
}

#[test]
fn sprites_follow_what_their_objects_are_made_of() {
    let mut test = Test::new("parts");
    with_objects(&mut test);
    let set = |change: &str| json!({ "sprite": "Chest", "object": "Chest", "change": change });
    match test.tool(
        "sprite_set",
        set("(pixels_per_meter: 32, directions: Four)"),
    ) {
        Ok(said) => assert!(
            said.contains("up (1)") && said.contains("left (1)"),
            "{said}"
        ),
        Err(problem) if problem.contains("graphics") => return println!("skipped: {problem}"),
        Err(problem) => panic!("{problem}"),
    }
    let file = "sprites/Chest.sprite.ron";
    let state = |test: &mut Test| {
        test.robot.workspace().refresh();
        test.robot.workspace().sprite_state(file).unwrap().clone()
    };
    assert_eq!(state(&mut test), State::Fresh);
    let color = |test: &Test| {
        let image = image::open(test.folder.join("images/Chest.png")).unwrap();
        let image = image.into_rgba8();
        image.pixels().find(|p| p.0[3] == 255).copied().unwrap()
    };
    let red = color(&test);
    assert!(red.0[0] > red.0[2], "{red:?}");
    test.write(
        "materials/paint.material.ron",
        b"(color: (0.05, 0.1, 0.9, 1.0))",
    );
    assert_eq!(state(&mut test), State::Outdated);
    test.tool("sprite_make", json!({ "sprite": "Chest" }))
        .unwrap();
    assert_eq!(state(&mut test), State::Fresh);
    let blue = color(&test);
    assert!(blue.0[2] > blue.0[0], "{blue:?}");

    // Own colors, from a list and from a picture anywhere.
    let list = test.folder.join("mine.hex");
    std::fs::write(&list, "ff0000\n00ff00\n101010\n").unwrap();
    let own = json!({ "sprite": "Chest", "palette": list.to_string_lossy(), "change": "(looks: PixelArt)" });
    test.tool("sprite_set", own).unwrap();
    assert!(test.is_there("palettes/mine.hex"));
    let image = image::open(test.folder.join("images/Chest_pixel.png")).unwrap();
    let allowed = [[255, 0, 0], [0, 255, 0], [16, 16, 16]];
    for pixel in image.into_rgba8().pixels().filter(|p| p.0[3] > 0) {
        assert!(
            allowed.contains(&[pixel.0[0], pixel.0[1], pixel.0[2]]),
            "{pixel:?}"
        );
    }
    std::thread::sleep(Duration::from_millis(20));
    test.write("palettes/mine.hex", b"0000ff\nffffff\n");
    assert_eq!(state(&mut test), State::Outdated);
    let picture = test.folder.join("sunset.png");
    let colors = image::RgbaImage::from_fn(8, 8, |x, _| match x < 4 {
        true => image::Rgba([250, 120, 30, 255]),
        false => image::Rgba([40, 20, 60, 255]),
    });
    colors.save(&picture).unwrap();
    let own = json!({ "sprite": "Chest", "palette": picture.to_string_lossy() });
    test.tool("sprite_set", own).unwrap();
    assert!(test.is_there("palettes/sunset.hex"));
    assert_eq!(state(&mut test), State::Fresh);

    // The object of the scene still names the material. Without it, only the
    // images are left in a game.
    let workspace = test.robot.workspace();
    workspace.save();
    let project = workspace.project.clone();
    let spare = super::only_for_pictures(&project, &project.files());
    assert_eq!(spare, ["sprites/Chest 3D.prefab.ron"]);
    let on_scene = id(&mut test, "Chest");
    let workspace = test.robot.workspace();
    workspace.document.remove(&[on_scene]);
    workspace.save();
    let mut spare = super::only_for_pictures(&project, &project.files());
    spare.sort();
    assert_eq!(
        spare,
        [
            "materials/paint.material.ron",
            "sprites/Chest 3D.prefab.ron"
        ]
    );
}

/// Things and figures that are made from numbers, one of them walking.
#[test]
fn things_from_numbers_become_sprites() {
    let mut test = Test::new("numbers");
    let objects = json!({ "objects": [
        { "kind": "Chest", "name": "Loot" },
        { "kind": "Hiker", "name": "Walker", "position": [3, 0, 0] },
    ]});
    test.tool("objects_create", objects).unwrap();
    test.robot.wait(2);
    let walk = "(pixels_per_meter: 48, looks: Smooth, show: Animations([(animation: \"Walk\", pictures: 4)]))";
    for (name, change) in [
        ("Loot", "(pixels_per_meter: 48, looks: Smooth)"),
        ("Walker", walk),
    ] {
        let set = json!({ "sprite": name, "object": name, "change": change });
        match test.tool("sprite_set", set) {
            Ok(_) => {}
            Err(problem) if problem.contains("graphics") => {
                return println!("skipped: {problem}");
            }
            Err(problem) => panic!("{problem}"),
        }
    }
    let image = |name: &str| image::open(test.folder.join(format!("images/{name}.png"))).unwrap();
    let (loot, walker) = (image("Loot").into_rgba8(), image("Walker").into_rgba8());
    if let Ok(folder) = std::env::var("SPRITES_OUT") {
        loot.save(format!("{folder}/Loot.png")).unwrap();
        walker.save(format!("{folder}/Walker.png")).unwrap();
    }
    let seen = |image: &image::RgbaImage| image.pixels().filter(|pixel| pixel.0[3] > 200).count();
    assert!(seen(&loot) > 900, "{}", seen(&loot));
    assert!(seen(&walker) > 4 * 900, "{}", seen(&walker));
}

#[test]
fn a_whole_scene_becomes_fake_3d_and_comes_back() {
    let mut test = Test::new("whole");
    let boxes: Vec<Value> = (0..3)
        .map(|x| {
            json!({ "kind": "Cube", "name": format!("Box {x}"), "position": [x * 3, 1, 0],
                "rotation": [0, x * 30, 0] })
        })
        .collect();
    test.tool("objects_create", json!({ "objects": boxes }))
        .unwrap();
    let ground = json!({ "objects": [
        { "kind": "Plane", "name": "Field", "scale": [50, 1, 50] },
        { "name": "Hero", "prefab": "models/hero.glb", "position": [0, 0, 5] },
    ]});
    test.tool("objects_create", ground).unwrap();
    test.robot.wait(3);
    let plan = test
        .tool("scene_fake_3d", json!({ "only_look": true }))
        .unwrap();
    // The same thing at another angle needs no pictures of its own.
    assert!(plan.contains("Box (3,"), "{plan}");
    assert!(
        plan.contains("Field (1, 50.0 m, 2 triangles): Stays 3D"),
        "{plan}"
    );
    assert!(!test.robot.workspace().has_fakes());

    // Few pictures, because computers without a graphics card take minutes for many.
    let all = json!({ "size": "Small", "look": "Old games",
        "choices": { "Box": "Fake 3D", "Hero": "Flat picture" } });
    let made = test.tool("scene_fake_3d", all).unwrap();
    if made.contains("graphics") {
        return println!("skipped: {made}");
    }
    assert!(made.starts_with("4 objects"), "{made}");
    assert!(!made.contains("Problem"), "{made}");
    test.robot.wait(3);
    let shown = |test: &mut Test| {
        let world = &mut test.robot.workspace().live.app.world;
        let mut pictures = world.query::<&real_runtime::FakePicture>();
        let mut hidden = world.query::<&real_engine::prelude::Unshown>();
        (
            pictures.iter(world).count(),
            hidden.iter(world).count() >= 4,
        )
    };
    assert_eq!(shown(&mut test), (4, true));
    test.tool("scene_fake_3d", json!({ "show": false }))
        .unwrap();
    test.robot.wait(2);
    assert_eq!(shown(&mut test), (0, false));
    test.tool("scene_fake_3d", json!({ "show": true })).unwrap();
    test.robot.wait(2);
    assert_eq!(shown(&mut test), (4, true));
    // One step takes all of it back.
    test.robot.workspace().undo();
    test.robot.wait(2);
    assert_eq!(shown(&mut test), (0, false));
}

#[test]
fn the_left_side_can_be_the_right_one_mirrored() {
    let mut test = Test::new("mirrored");
    with_objects(&mut test);
    let set = |mirrored: bool| {
        json!({ "sprite": "Truck", "object": "Truck", "change":
            format!("(pixels_per_meter: 32, looks: Smooth, directions: Four, mirrored: {mirrored})") })
    };
    let wide = |test: &Test| {
        let image = image::open(test.folder.join("images/Truck.png")).unwrap();
        image.width() * image.height()
    };
    match test.tool("sprite_set", set(false)) {
        Ok(_) => {}
        Err(problem) if problem.contains("graphics") => return println!("skipped: {problem}"),
        Err(problem) => panic!("{problem}"),
    }
    let whole = wide(&test);
    let prefab = |test: &Test| {
        std::fs::read_to_string(test.folder.join("sprites/Truck.prefab.ron")).unwrap()
    };
    assert!(!prefab(&test).contains("mirrored:true"));
    let said = test.tool("sprite_set", set(true)).unwrap();
    assert!(
        said.contains("left (1)") && said.contains("3 pictures"),
        "{said}"
    );
    assert!(wide(&test) <= whole, "{} of {whole}", wide(&test));
    assert_eq!(prefab(&test).matches("mirrored:true").count(), 1);
}
