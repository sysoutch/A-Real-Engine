//! Makes models with a program that only pretends to be URage Now.

use std::path::PathBuf;
use std::time::Duration;

use serde_json::{json, Value};

use super::{Fake, Form, Phase, Step};
use crate::assistant::{call, Outcome};
use crate::pictures::Robot;
use crate::templates::{Game, Kind, Recipe};

struct Test {
    robot: Robot,
    fake: Fake,
    folder: PathBuf,
}

impl Drop for Test {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.folder).ok();
    }
}

fn picture() -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    let picture = image::RgbaImage::from_pixel(8, 6, image::Rgba([200, 90, 40, 255]));
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

impl Test {
    fn new(name: &str, time: u64) -> Self {
        let folder = format!("real_urage_{}_{name}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        let mut robot = Robot::new(|_| {}, None);
        let recipe = Recipe::new("Models", Kind::ThreeD, Game::Empty);
        robot.editor.create(&folder, &recipe);
        robot.wait(2);
        let fake = Fake::start(picture(), Duration::from_millis(time));
        let address = fake.address.clone();
        robot.workspace().urage.set_address(&address, true).unwrap();
        let mut test = Self {
            robot,
            fake,
            folder,
        };
        test.until(|test| test.robot.workspace().urage.answers);
        test
    }

    fn until(&mut self, done: impl Fn(&mut Self) -> bool) {
        for _ in 0..1000 {
            self.robot.workspace().follow_urage(None);
            if done(self) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("still {:?}", self.robot.workspace().urage.phase);
    }

    fn end(&mut self) -> Phase {
        self.until(|test| !test.robot.workspace().urage.is_working());
        self.robot.workspace().urage.phase.clone()
    }

    fn tool(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        let state = &mut Default::default();
        match call(&mut self.robot.editor, state, name, &arguments)? {
            Outcome::Done(text) | Outcome::Shown(_, text) => Ok(text),
            _ => panic!("{name} answers with something else"),
        }
    }
}

#[test]
fn a_name_comes_from_the_words() {
    let form = |about: &str| Form {
        about: about.into(),
        ..Default::default()
    };
    let chest = form("A wooden treasure chest with iron bands");
    assert_eq!(chest.chosen_name(), "wooden treasure chest");
    assert_eq!(form("Old oak, very wide").chosen_name(), "old oak");
    assert_eq!(form("").chosen_name(), "model");
    assert!(form("A sandy beach with palms").is_terrain());
    assert!(!chest.is_terrain());
}

#[test]
fn words_become_a_model_with_a_low_poly_version() {
    let mut test = Test::new("words", 20);
    let workspace = test.robot.workspace();
    assert!(workspace.make_model().is_err(), "there are no words yet");
    workspace.urage.form.about = "A wooden crate".into();
    workspace.make_model().unwrap();
    assert!(workspace.make_model().is_err(), "one at a time");
    assert_eq!(test.end(), Phase::Look);
    assert_eq!(test.fake.state().asked, ["/api/image-generate"]);
    test.robot.workspace().go_on(false).unwrap();
    let file = "models/wooden crate.glb";
    assert_eq!(test.end(), Phase::Done(file.into()));
    for name in [file, "models/wooden crate_low.glb"] {
        assert!(test.folder.join(name).is_file(), "{name}");
    }
    {
        let state = test.fake.state();
        assert_eq!(
            state.asked[1..],
            [
                "/api/model3d-generate",
                "/api/model3d-remesh",
                "/api/model3d-lowpoly-generate"
            ]
        );
        assert_eq!(state.most, 1);
        let sent = state.told[1]["imageInput"].as_str().unwrap();
        assert!(sent.starts_with("data:image/png;base64,"));
        assert_eq!(state.told[2]["method"], "quadremesher");
        assert_eq!(state.told[2]["modelId"], "m1");
        assert_eq!(state.told[3]["modelId"], "m2");
        assert_eq!(state.told[3]["targetFaces"], 600);
    }
    // Nothing is replaced unless somebody says so.
    let workspace = test.robot.workspace();
    assert!(workspace.make_model().unwrap_err().contains("already is"));
    workspace.urage.form.replace = true;
    assert!(workspace.check_form().is_ok());
}

#[test]
fn it_goes_on_where_it_failed_waits_for_others_and_can_be_stopped() {
    let mut test = Test::new("trouble", 30);
    test.fake.state().broken = Some("/api/model3d-remesh");
    test.fake.state().busy = true;
    let order = json!({ "name": "lamp", "about": "A brass lamp" });
    let said = test.tool("model_generate", order.clone()).unwrap();
    assert!(said.contains("lamp"), "{said}");
    test.until(|test| test.robot.workspace().urage.waiting);
    assert!(test.fake.state().asked.is_empty(), "somebody else is at it");
    assert!(test.tool("model_generate", order).is_err());
    test.fake.state().busy = false;
    let Phase::Failed(Step::Mesh, problem) = test.end() else {
        panic!("{:?}", test.robot.workspace().urage.phase);
    };
    assert_eq!(problem, "ComfyUI is not running.");
    test.fake.state().broken = None;
    test.fake.state().asked.clear();
    test.tool("model_generate_status", json!({ "again": true }))
        .unwrap();
    assert_eq!(test.end(), Phase::Done("models/lamp.glb".into()));
    // The picture and the model were there already.
    assert_eq!(
        test.fake.state().asked,
        ["/api/model3d-remesh", "/api/model3d-lowpoly-generate"]
    );
    let said = test.tool("model_generate_status", json!({})).unwrap();
    assert!(said.contains("models/lamp_low.glb"), "{said}");

    // Stopped in the middle of a long step.
    test.fake.state().time = Duration::from_secs(20);
    test.fake.state().asked.clear();
    let order = json!({ "name": "vase", "about": "A clay vase" });
    test.tool("model_generate", order).unwrap();
    test.until(|test| !test.fake.state().asked.is_empty());
    test.tool("model_generate_status", json!({ "cancel": true }))
        .unwrap();
    assert_eq!(test.end(), Phase::Form);
    assert_eq!(test.fake.state().asked, ["/api/image-generate"]);
    assert_eq!(test.fake.state().most, 1);
    assert!(!test.folder.join("models/vase.glb").exists());
}

#[test]
fn without_the_program_it_says_what_to_do() {
    let mut test = Test::new("missing", 1);
    let urage = &mut test.robot.workspace().urage;
    assert!(urage.set_address("http://example.com:80", true).is_err());
    // Also while it is just being asked at the old address.
    urage.look_again();
    urage.follow_probe();
    urage.set_address("http://127.0.0.1:9", true).unwrap();
    test.until(|test| !test.robot.workspace().urage.answers);
    let order = json!({ "name": "lamp", "about": "A brass lamp" });
    let problem = test.tool("model_generate", order).unwrap_err();
    assert!(problem.contains("start it"), "{problem}");
}
