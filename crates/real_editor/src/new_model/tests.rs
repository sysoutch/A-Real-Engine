//! The way from words and a picture to a model that an assistant builds.

use serde_json::json;

use super::Way;
use crate::assistant::call;
use crate::pictures::Robot;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Dialog;

fn picture() -> Vec<u8> {
    let mut png = std::io::Cursor::new(Vec::new());
    let picture = image::RgbaImage::from_pixel(8, 6, image::Rgba([200, 90, 40, 255]));
    picture.write_to(&mut png, image::ImageFormat::Png).unwrap();
    png.into_inner()
}

#[test]
fn an_assistant_is_asked_and_its_model_shows() {
    let folder = std::env::temp_dir().join(format!("real_new_model_{}", std::process::id()));
    let mut robot = Robot::new(|_| {}, None);
    let recipe = Recipe::new("Models", Kind::ThreeD, Game::Empty);
    robot.editor.create(&folder, &recipe);
    robot.wait(2);
    let workspace = robot.workspace();
    workspace
        .project
        .write("images/lamp.png", picture())
        .unwrap();

    // A picture of the project is for the assistant.
    workspace.open_new_model(Some("images/lamp.png"));
    assert_eq!(workspace.new_model.way, Way::Assistant);
    workspace.urage.form.picture = None;
    assert!(workspace.ask_assistant().unwrap_err().contains("Say what"));

    workspace.choose_picture("images/lamp.png");
    workspace.urage.form.about = "An old lamp with a hook".into();
    workspace.new_model.height = 0.4;
    workspace.new_model.moves = "the door".into();
    let text = workspace.ask_assistant().unwrap();
    for part in [
        "`model`: \"old lamp\"",
        ".references/old lamp.png",
        "0.40 m",
        "the door",
        "An old lamp with a hook",
    ] {
        assert!(text.contains(part), "{part} is missing in:\n{text}");
    }
    assert!(workspace.project.path(".references/old lamp.png").exists());
    assert!(!workspace.new_model.is_ready());

    // The open window is in nobody's way, and counts what is built.
    let parts = json!([{ "size": [0.2, 0.4, 0.2], "at": [0, 0.2, 0], "color": "#8a5a2b" }]);
    let arguments = json!({ "model": "old lamp", "parts": parts });
    let state = &mut Default::default();
    let answer = call(&mut robot.editor, state, "model_build", &arguments);
    assert!(answer.is_ok(), "{:?}", answer.err());
    let create = json!({ "objects": [{ "name": "Box" }] });
    call(&mut robot.editor, state, "objects_create", &create).unwrap();
    let workspace = robot.workspace();
    assert!(workspace.new_model.is_ready());
    robot.wait(2);
    let workspace = robot.workspace();
    assert!(!workspace.new_model.is_ready(), "it was shown");

    // Opened again, it is about the next model.
    workspace.dialog = None;
    workspace.open_new_model(None);
    assert_eq!(workspace.new_model.way, Way::BuiltIn);
    assert!(workspace.new_model.asked.is_none() && workspace.urage.form.about.is_empty());
    assert!(matches!(workspace.dialog, Some(Dialog::NewModel)));

    // The name is taken now.
    workspace.urage.form.about = "Old lamp".into();
    assert!(workspace
        .ask_assistant()
        .unwrap_err()
        .contains("already is"));
    workspace.urage.form.replace = true;
    workspace.ask_assistant().unwrap();
    std::fs::remove_dir_all(&folder).ok();
}
