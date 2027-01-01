//! Models made of nodes: connected with the mouse in the tab Nodes, and looked
//! at in all states and window sizes.

use std::path::Path;

use egui::{vec2, Key, Modifiers};

use super::nodes::Done;
use super::{Robot, PANEL_SIZES, SIZE};
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Tab;

/// How long a model and its picture may take.
const BUILT: u32 = 30;
const FENCE: &str = "models/fence.geometry.ron";

const ROCK: &str = r##"
## Variables
- size: number = 1, shown

## Steps
- ball = ball(radius: size, detail: 4)
- bumps = noise at(size: 0.5, high: 0.3)
- rough = push(shape: ball, by: bumps)
- result(shape: paint(shape: rough, color: "#7d7a70"))
"##;

/// Everything that is wrong shows somewhere: an unknown variable, a missing
/// shape, and numbers for which there is nothing.
const BROKEN: &str = r#"(nodes: {
    1: (kind: "ball", at: (0.0, 0.0), with: {"radius": From(4, "value")}),
    2: (kind: "push", at: (260.0, 0.0)),
    3: (kind: "result", at: (520.0, 0.0), with: {"shape": From(2, "shape")}),
    4: (kind: "get", of: "gone", at: (-240.0, 20.0)),
})"#;

fn write(robot: &mut Robot, file: &str, text: &str) -> Done {
    let project = &robot.workspace().project;
    project
        .write(file, text)
        .map_err(|error| error.to_string())?;
    robot.workspace().refresh();
    robot.wait(5);
    Ok(())
}

/// A bench for two, from nothing, as someone would who does it the first time.
fn by_hand(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let button = robot.spot("new geometry")?;
    robot.click(button);
    robot.wait(5);
    robot.save_picture(&name("02-name"))?;
    robot.command(Key::A);
    robot.write_text("bench");
    robot.press(Key::Enter, Modifiers::NONE);
    robot.wait(5);
    robot.save_picture(&name("03-first-steps"))?;
    let button = robot.spot("A box")?;
    robot.click(button);
    robot.wait(BUILT);
    robot.save_picture(&name("04-box"))?;

    // Something between the two: the last one wanted replaces the wire.
    let graph = robot.workspace().spot("graph").ok_or("no graph")?;
    robot.point(graph.left_bottom() + vec2(200.0, -40.0));
    let from = robot.spot("output 1 result")?;
    let to = from + vec2(-60.0, -120.0);
    robot.drag(from, to);
    robot.wait(20);
    robot.save_picture(&name("05-what-fits"))?;
    let bevel = robot.choose_node("bevel")?;
    robot.connect(&format!("output {bevel} result"), "input 2 shape")?;
    let more = robot.spot("more 1");
    if let Ok(more) = more {
        robot.click(more);
    }
    robot.wait(BUILT);
    robot.save_picture(&name("06-bevel"))?;
    let tidy = robot.spot("tidy nodes")?;
    robot.click(tidy);
    robot.press(Key::F, Modifiers::NONE);
    robot.wait(BUILT);
    robot.save_picture(&name("07-tidy"))?;
    Ok(())
}

/// A whole model: values, the picture, variables and menus.
fn fence(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let made = real_geometry::from_markdown(real_geometry::EXAMPLE);
    let made = made.map_err(|problems| format!("{problems:?}"))?;
    write(robot, FENCE, &crate::nodes::tidy_model(made.graph).write())?;
    robot.workspace().open_nodes(FENCE);
    robot.wait(BUILT);
    robot.save_picture(&name("10-fence"))?;
    for (button, picture) in [
        ("node values", "11-values"),
        ("model follows", "12-follows"),
    ] {
        let button = robot.spot(button)?;
        robot.click(button);
        robot.wait(BUILT);
        robot.save_picture(&name(picture))?;
    }
    for (node, picture) in [(1, "13-points"), (5, "14-curve"), (3, "15-post")] {
        let node = robot.workspace().spot(&format!("node {node}"));
        let node = node.ok_or("the node is not there")?;
        robot.click(node.center_top() + vec2(0.0, 10.0));
        robot.wait(BUILT);
        robot.save_picture(&name(picture))?;
    }
    let button = robot.spot("model follows")?;
    robot.click(button);
    let model = robot.spot("model picture")?;
    robot.drag(model, model + vec2(90.0, 30.0));
    robot.scroll(model, -2.0);
    robot.wait(5);
    robot.save_picture(&name("16-turned"))?;
    let corner = robot.spot("model corner")?;
    robot.drag(corner, corner + vec2(-120.0, 90.0));
    robot.wait(5);
    robot.save_picture(&name("17-larger"))?;
    for variable in ["path", "height", "wood"] {
        let row = robot.spot(&format!("variable {variable}"))?;
        robot.click(row);
        robot.wait(12);
        robot.save_picture(&name(&format!("18-variable-{variable}")))?;
        let row = robot.spot(&format!("variable {variable}"))?;
        robot.click(row);
    }
    // A socket becomes something that every object can set.
    let socket = robot.spot("output 4 result")?;
    robot.point(socket);
    robot.wait(60);
    robot.save_picture(&name("19-tooltip"))?;
    let add = robot.spot("add node")?;
    robot.click(add);
    robot.wait(20);
    robot.save_picture(&name("20-list"))?;
    robot.write_text("noise");
    robot.wait(5);
    robot.save_picture(&name("21-search"))?;
    robot.press(Key::Escape, Modifiers::NONE);
    let files = robot.spot("node files")?;
    robot.click(files);
    robot.wait(12);
    robot.save_picture(&name("22-files"))?;
    robot.press(Key::Escape, Modifiers::NONE);
    robot.wait(5);
    let text = robot.spot("nodes as text")?;
    robot.click(text);
    robot.wait(12);
    robot.save_picture(&name("23-markdown"))?;
    robot.click(text);
    robot.wait(5);
    Ok(())
}

/// What an object shows follows the graph, and every step can be undone.
fn in_scene(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let button = robot.spot("model to scene")?;
    robot.click(button);
    robot.wait(5);
    let stands = crate::panels::find_by_name(&robot.workspace().document, "fence");
    println!("the model is in the scene: {}", stands.is_some());
    robot.workspace().show = Some(Tab::Scene);
    robot.wait(BUILT);
    robot.save_picture(&name("24-scene"))?;
    let edit = robot.spot("edit geometry")?;
    robot.click(edit);
    robot.wait(12);
    let row = robot.spot("variable height")?;
    robot.click(row);
    robot.wait(5);
    let file = robot.workspace().project.path(FENCE);
    let read = || std::fs::read_to_string(&file).unwrap_or_default();
    let before = read();
    let graph = robot.workspace().spot("graph").ok_or("no graph")?;
    robot.point(graph.left_bottom() + vec2(260.0, -40.0));
    robot.command(Key::A);
    robot.press(Key::Delete, Modifiers::NONE);
    robot.wait(BUILT);
    println!("deleting changes the file: {}", read() != before);
    robot.save_picture(&name("25-empty"))?;
    robot.command(Key::Z);
    robot.wait(BUILT);
    println!("undo brings the same file back: {}", read() == before);
    // Another program writes the file.
    write(robot, FENCE, &before.replace("1.2", "2.5"))?;
    robot.wait(BUILT);
    robot.save_picture(&name("26-from-outside"))?;
    robot.point(graph.left_bottom() + vec2(260.0, -40.0));
    robot.command(Key::Z);
    robot.wait(5);
    println!("and that can be undone: {}", read() == before);
    Ok(())
}

/// Values that differ for each place, and nodes from other graphs.
fn rock(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let file = "models/rock.geometry.ron";
    let made = real_geometry::from_markdown(ROCK).map_err(|problems| format!("{problems:?}"))?;
    write(robot, file, &crate::nodes::tidy_model(made.graph).write())?;
    robot.workspace().open_nodes(file);
    robot.wait(BUILT);
    robot.save_picture(&name("27-differs"))?;
    let count = |robot: &mut Robot| {
        let path = robot.workspace().project.path(file);
        let text = std::fs::read_to_string(path).unwrap_or_default();
        real_geometry::Graph::read(&text).map_or(0, |graph| graph.nodes.len())
    };
    let before = count(robot);
    let graph = robot.workspace().spot("graph").ok_or("no graph")?;
    robot.point(graph.left_bottom() + vec2(200.0, -60.0));
    for (what, text) in [
        ("of a script", r#"(nodes: {1: (kind: "on frame")})"#),
        ("of a model", r#"(nodes: {1: (kind: "ball")})"#),
    ] {
        robot.frame(vec![egui::Event::Paste(text.into())], None);
        robot.wait(5);
        println!("pasting a node {what} adds {}", count(robot) - before);
        robot.save_picture(&name(&format!("28-pasted {what}")))?;
    }
    Ok(())
}

fn mistakes(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let file = "models/broken.geometry.ron";
    write(robot, file, BROKEN)?;
    robot.workspace().open_nodes(file);
    robot.wait(BUILT);
    robot.save_picture(&name("30-mistakes"))?;
    let pill = robot.spot("node mistakes")?;
    robot.click(pill);
    robot.wait(12);
    robot.save_picture(&name("31-list"))?;
    robot.press(Key::Escape, Modifiers::NONE);
    write(robot, file, r#"(nodes: {1: (kind: "ball")})"#)?;
    robot.wait(BUILT);
    robot.save_picture(&name("32-no-result"))?;
    let add = robot.spot("add result")?;
    robot.click(add);
    robot.wait(BUILT);
    robot.save_picture(&name("33-result-added"))?;
    write(robot, file, "this is no graph")?;
    robot.wait(BUILT);
    robot.save_picture(&name("34-not-read"))?;
    Ok(())
}

fn sizes(robot: &mut Robot, folder: &Path) -> Done {
    for size in PANEL_SIZES {
        robot.size = size;
        robot.workspace().open_nodes(FENCE);
        robot.wait(12);
        let graph = robot.workspace().spot("graph").ok_or("no graph")?;
        robot.point(graph.left_bottom() + vec2(120.0, -60.0));
        robot.press(Key::F, Modifiers::NONE);
        robot.wait(BUILT);
        robot.save_picture(&folder.join(format!("40-{}.png", size.0)))?;
        if let Some(menu) = robot.workspace().spot("model menu") {
            robot.click(menu.center());
            robot.wait(12);
            robot.save_picture(&folder.join(format!("41-{}-menu.png", size.0)))?;
            robot.press(Key::Escape, Modifiers::NONE);
        }
    }
    robot.size = SIZE;
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-models", std::process::id()));
    let recipe = Recipe::new("Models", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.workspace().show = Some(Tab::Nodes);
    robot.wait(5);
    robot.save_picture(&folder.join("01-nothing.png"))?;
    by_hand(robot, folder)?;
    fence(robot, folder)?;
    in_scene(robot, folder)?;
    rock(robot, folder)?;
    mistakes(robot, folder)?;
    sizes(robot, folder)
}
