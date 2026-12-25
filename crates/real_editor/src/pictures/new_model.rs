//! Pictures of the window for new models in all its states.

use std::path::Path;

use real_runtime::AssetKind;
use serde_json::json;

use super::{painted_crate, Robot, SIZE};
use crate::new_model::Way;
use crate::templates::{Game, Kind, Recipe};
use crate::urage::Fake;

type Done = Result<(), String>;

const SIZES: [(&str, (u32, u32)); 5] = [
    ("", SIZE),
    ("-laptop", (1280, 800)),
    ("-small", (800, 600)),
    ("-tiny", (430, 720)),
    ("-huge", (2560, 1440)),
];
const WORDS: &str = "An old street lamp of cast iron, with a warm light and a small roof";

fn all_sizes(robot: &mut Robot, folder: &Path, name: &str) -> Done {
    for (end, size) in SIZES {
        robot.size = size;
        robot.wait(4);
        robot.save_picture(&folder.join(format!("{name}{end}.png")))?;
    }
    robot.size = SIZE;
    robot.wait(2);
    Ok(())
}

fn click(robot: &mut Robot, spot: &str) -> Done {
    let place = robot.spot(spot)?;
    robot.click(place);
    robot.wait(3);
    Ok(())
}

/// What an assistant sends for the lamp, each time with a longer arm.
fn lamp(round: u32) -> serde_json::Value {
    let arm = 0.4 + 0.2 * round as f32;
    json!({
        "model": "old street lamp",
        "picture": ".references/old street lamp.png",
        "parts": [
            { "name": "Foot", "shape": "turned", "sides": 8, "line": [[0.26, 0], [0.26, 0.06], [0.2, 0.1], [0.18, 0.32], [0.1, 0.5]], "color": "#2f3b40", "skin": "iron" },
            { "name": "Pole", "shape": "round", "radius": 0.05, "height": 2.5, "at": [0, 1.7, 0], "color": "#2f3b40", "skin": "iron" },
            { "name": "Arm", "shape": "tube", "smooth": true, "points": [[0, 2.9, 0], [0.12, 3.15, 0], [arm, 3.2, 0]], "radius": 0.03, "color": "#2f3b40", "skin": "iron" },
            { "name": "Glass", "shape": "ball", "size": [0.26, 0.34, 0.26], "at": [arm, 2.95, 0], "color": "#ffd27a", "skin": "lamp" },
            { "name": "Roof", "shape": "round", "radius": 0.24, "top": 0.03, "height": 0.16, "at": [arm, 3.16, 0], "color": "#46565c", "skin": "iron" }
        ]
    })
}

/// The ways that need no other program.
pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-new-model", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Models", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    click(robot, "urage")?;
    all_sizes(robot, folder, "01-built-in")?;
    for (name, words) in [
        ("02-search", "a wooden box"),
        ("03-nothing", "telescope"),
        ("04-ground", "a beach with palms"),
        (
            "05-long",
            "averyveryverylongwordwithoutanyspaces and a lot more words that go on and on and on",
        ),
    ] {
        robot.workspace().urage.form.about = words.into();
        all_sizes(robot, folder, name)?;
    }
    robot.workspace().urage.form.about = WORDS.into();
    robot.wait(2);
    click(robot, "have it built")?;
    all_sizes(robot, folder, "06-assistant")?;
    // The set-up of new projects is taken away to show how it is without.
    let skill = robot.workspace().project.path(".mcp.json");
    let kept = std::fs::read(&skill).ok();
    std::fs::remove_file(&skill).ok();
    robot.workspace().urage.form.about.clear();
    robot.wait(2);
    robot.save_picture(&folder.join("07-not-set-up.png"))?;
    click(robot, "set up")?;
    if let Some(kept) = kept {
        std::fs::write(&skill, kept).map_err(|error| error.to_string())?;
    }
    robot.workspace().urage.form.about = WORDS.into();
    click(robot, "my own height")?;
    robot.workspace().new_model.height = 3.3;
    robot.workspace().new_model.moves = "the glass door of the lamp".into();
    let photo = folder.join("lamp photo.png");
    std::fs::write(&photo, painted_crate()?).map_err(|error| error.to_string())?;
    robot.workspace().choose_picture_file(&photo);
    std::fs::remove_file(&photo).ok();
    let fake = Fake::start(painted_crate()?, std::time::Duration::from_millis(100));
    robot.urage_at(&fake)?;
    robot.wait(20);
    all_sizes(robot, folder, "08-with-picture")?;
    click(robot, "copy request")?;
    all_sizes(robot, folder, "09-copied")?;
    let asked = robot.workspace().new_model.asked.clone();
    let asked = asked.ok_or("nothing was asked for")?;
    std::fs::write(folder.join("request.txt"), &asked.text).map_err(|error| error.to_string())?;
    crate::assistant::note("Looked at the picture of the lamp");
    robot.tool("model_build", lamp(0))?;
    robot.wait(60);
    all_sizes(robot, folder, "10-built")?;
    robot.tool("model_build", lamp(2))?;
    robot.wait(60);
    robot.save_picture(&folder.join("11-built-again.png"))?;
    robot.workspace().dialog = None;
    robot.tool("model_build", lamp(1))?;
    robot.wait(10);
    robot.save_picture(&folder.join("12-ready.png"))?;
    click(robot, "urage")?;
    robot.wait(40);
    click(robot, "place model")?;
    robot.wait(20);
    robot.save_picture(&folder.join("13-in-the-scene.png"))?;

    // URage Now paints a picture for the assistant.
    robot.workspace().open_new_model(None);
    robot.workspace().new_model.way = Way::Assistant;
    robot.workspace().urage.form.about = WORDS.into();
    robot.workspace().urage.form.name = "second lamp".into();
    robot.wait(5);
    click(robot, "paint one")?;
    robot.until(|workspace| !workspace.urage.is_working())?;
    robot.wait(5);
    all_sizes(robot, folder, "14-painted")?;
    click(robot, "for assistant")?;
    robot.save_picture(&folder.join("15-painted-taken.png"))?;
    robot.workspace().new_model.way = Way::BuiltIn;
    robot.workspace().urage.form.about = "barrel".into();
    robot.wait(3);
    click(robot, "kind barrel")?;
    robot.wait(20);
    robot.save_picture(&folder.join("16-barrel-in-the-scene.png"))
}

/// The window for models from URage Now in every state, with a program that
/// only pretends to be URage Now.
pub fn urage(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    use crate::urage::Step;
    let mut number = 0;
    let mut save = |robot: &mut Robot, name: &str| {
        number += 1;
        robot.save_picture(&folder.join(format!("{number:02}-{name}.png")))
    };
    let project = folder.join(format!("project-{}-urage", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Models", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    save(robot, "without")?;
    let fake = Fake::start(painted_crate()?, std::time::Duration::from_millis(100));
    robot.urage_at(&fake)?;
    robot.workspace().open_urage(None);
    robot.wait(20);
    save(robot, "form")?;
    robot.workspace().urage.form.about =
        "A wooden crate with iron corners and rivets, painted by hand".into();
    robot.wait(3);
    save(robot, "filled")?;
    robot.workspace().urage.form.about = "A sandy beach with a few palms".into();
    robot.wait(3);
    save(robot, "terrain")?;
    robot.workspace().urage.form.about = "A wooden crate with iron corners".into();
    let pictures = robot.spot("from a picture")?;
    robot.click(pictures);
    robot.wait(3);
    save(robot, "from-picture")?;
    let file = folder.join("crate photo.png");
    std::fs::write(&file, painted_crate()?).map_err(|error| error.to_string())?;
    robot.workspace().choose_picture_file(&file);
    std::fs::remove_file(&file).ok();
    robot.wait(3);
    save(robot, "picture-chosen")?;
    let words = robot.spot("from words")?;
    robot.click(words);
    robot.wait(2);

    fake.state().busy = true;
    let make = robot.spot("make model")?;
    robot.click(make);
    robot.until(|workspace| workspace.urage.waiting)?;
    save(robot, "waiting")?;
    fake.state().time = std::time::Duration::from_secs(3);
    fake.state().busy = false;
    robot.until(|workspace| !workspace.urage.waiting)?;
    robot.workspace().urage.since -= std::time::Duration::from_secs(41);
    robot.wait(2);
    save(robot, "painting")?;
    robot.until(|workspace| !workspace.urage.is_working())?;
    save(robot, "look")?;
    let go_on = robot.spot("go on")?;
    robot.click(go_on);
    robot.until(|workspace| workspace.urage.step == Step::Model)?;
    robot.wait(5);
    robot.workspace().urage.since -= std::time::Duration::from_secs(74);
    robot.wait(2);
    save(robot, "building")?;
    robot.workspace().dialog = None;
    robot.wait(20);
    save(robot, "closed")?;
    robot.workspace().open_urage(None);
    fake.state().time = std::time::Duration::from_millis(100);
    fake.state().broken = Some("/api/model3d-remesh");
    robot.wait(20);
    robot.until(|workspace| !workspace.urage.is_working())?;
    save(robot, "failed")?;
    fake.state().broken = None;
    let again = robot.spot("try again")?;
    robot.click(again);
    robot.until(|workspace| !workspace.urage.is_working())?;
    robot.show_folder(AssetKind::Model, folder)?;
    save(robot, "finished")?;
    for (name, size) in [("small", (800, 600)), ("tiny", (480, 640))] {
        robot.size = size;
        robot.wait(3);
        save(robot, &format!("finished-{name}"))?;
    }
    robot.workspace().open_urage(None);
    robot.workspace().urage.form.about = "A wooden crate with iron corners".into();
    robot.workspace().urage.form.name = "crate".into();
    robot.wait(3);
    save(robot, "form-tiny")?;
    robot.workspace().urage.form.replace = true;
    robot.size = (800, 600);
    robot.wait(3);
    save(robot, "form-small")?;
    fake.state().time = std::time::Duration::from_secs(5);
    let make = robot.spot("make model")?;
    robot.click(make);
    robot.until(|workspace| workspace.urage.usual[0].is_some())?;
    robot.size = (480, 640);
    robot.wait(5);
    save(robot, "painting-tiny")?;
    let stop = robot.spot("stop model")?;
    robot.click(stop);
    robot.until(|workspace| !workspace.urage.is_working())?;
    robot.size = SIZE;
    // The steps after the model come to their end first.
    fake.state().time = std::time::Duration::from_secs(1);
    robot.workspace().urage.form.look_first = false;
    robot.workspace().make_model()?;
    robot.until(|workspace| workspace.urage.step == Step::Mesh)?;
    robot.wait(2);
    let stop = robot.spot("stop model")?;
    robot.click(stop);
    robot.wait(1);
    save(robot, "stopping")?;
    robot.until(|workspace| !workspace.urage.is_working())?;
    // A model that got ready while the window was closed.
    fake.state().time = std::time::Duration::from_millis(100);
    robot.workspace().urage.form.look_first = false;
    robot.workspace().make_model()?;
    robot.workspace().dialog = None;
    robot.until(|workspace| !workspace.urage.is_working())?;
    robot.wait(3);
    save(robot, "ready")?;
    let button = robot.spot("urage")?;
    robot.click(button);
    robot.wait(20);
    save(robot, "ready-opened")?;
    let new = robot.spot("new model")?;
    robot.click(new);
    robot.workspace().urage.form.about = "A wooden crate".into();
    for (name, size) in [("", SIZE), ("-tiny", (480, 640))] {
        robot.size = size;
        // Nobody listens there.
        robot
            .workspace()
            .urage
            .set_address("http://127.0.0.1:9", true)?;
        robot.until(|workspace| !workspace.urage.answers)?;
        save(robot, &format!("not-running{name}"))?;
    }
    robot.workspace().dialog = None;
    robot.size = SIZE;
    let picture = painted_crate()?;
    robot
        .workspace()
        .project
        .write("images/chest.png", &picture)?;
    robot.show_folder(AssetKind::Image, folder)?;
    let tile = robot.spot("asset images/chest.png")?;
    robot.right_click(tile);
    robot.wait(20);
    save(robot, "image-menu")?;
    robot.workspace().open_urage(Some("images/chest.png"));
    robot.wait(20);
    save(robot, "from-project")
}
