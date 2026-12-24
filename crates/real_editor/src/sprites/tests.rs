//! Makes sprites in a real project, on an editor without a window. The
//! pictures need a graphics card; without one, the tests end early.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};

use super::{first_take, State};
use crate::assistant::{call, Outcome};
use crate::pictures::Robot;
use crate::templates::{Game, Kind, Recipe};

const FIGURE: &[u8] = include_bytes!("../../templates/models/figure.glb");
const CRATE: &[u8] = include_bytes!("../../templates/models/crate.glb");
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
        test.write("models/hero.glb", FIGURE);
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
    test.write("models/hero.glb", CRATE);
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
