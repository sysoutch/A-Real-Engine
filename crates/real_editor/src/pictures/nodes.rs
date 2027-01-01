//! Scripts made of nodes: made with the mouse as someone would who cannot write
//! code, and looked at in all states and window sizes.

use std::path::Path;

use egui::{vec2, Event, Key, Modifiers};

use real_engine::prelude::{Input, KeyCode};

use super::{Robot, PANEL_SIZES, SIZE};
use crate::nodes::write_markdown;
use crate::panels::find_by_name;
use crate::scripts::ScriptLanguage;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Tab;

pub(super) type Done = Result<(), String>;

impl Robot {
    pub(super) fn write_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())], None);
        self.wait(1);
    }

    pub(crate) fn press(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            let event = Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            };
            self.frame(vec![Event::ModifiersChanged(modifiers), event], None);
        }
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)], None);
    }

    pub(super) fn command(&mut self, key: Key) {
        self.press(key, Modifiers::COMMAND | Modifiers::CTRL);
    }

    /// Drags a wire from a socket into the empty space, and chooses the node
    /// that is wanted there. Returns the number of the new node.
    fn wire_to_new(&mut self, from: &str, by: egui::Vec2, words: &str) -> Result<u32, String> {
        let at = self.spot(from)?;
        self.drag(at, at + by);
        self.wait(1);
        self.choose_node(words)
    }

    pub(super) fn choose_node(&mut self, words: &str) -> Result<u32, String> {
        self.spot("node search")?;
        self.write_text(words);
        self.press(Key::Enter, Modifiers::NONE);
        self.wait(2);
        let nodes = self.workspace().nodes.newest();
        nodes.ok_or_else(|| format!("no node came from {words:?}"))
    }

    pub(super) fn hold_in_game(&mut self, key: KeyCode, down: bool) {
        let world = &mut self.workspace().shown().app.world;
        world.resource_mut::<Input>().set_key(key, down);
    }

    pub(super) fn connect(&mut self, from: &str, to: &str) -> Done {
        let (from, to) = (self.spot(from)?, self.spot(to)?);
        self.drag(from, to);
        Ok(())
    }

    /// Types something into the field of a socket.
    pub(super) fn fill(&mut self, socket: &str, text: &str) -> Done {
        let field = self.spot(&format!("field {socket}"))?;
        self.click(field);
        self.command(Key::A);
        self.write_text(text);
        self.press(Key::Enter, Modifiers::NONE);
        self.wait(1);
        Ok(())
    }
}

/// A new script with nothing in it.
pub(super) fn empty_script(robot: &mut Robot, name: &str, owner: &str) -> Done {
    let owner = find_by_name(&robot.workspace().document, owner);
    robot
        .workspace()
        .new_script(name, owner, ScriptLanguage::Nodes)
        .ok_or("no script")?;
    robot.wait(3);
    let graph = robot.workspace().spot("graph").ok_or("no graph")?;
    robot.point(graph.left_top() + vec2(20.0, 20.0));
    robot.command(Key::A);
    robot.press(Key::Delete, Modifiers::NONE);
    robot.wait(1);
    Ok(())
}

/// The coin: only the player collects it, with a sound.
fn coin(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    empty_script(robot, "coin", "Box")?;
    robot.save_picture(&name("04-empty"))?;
    let graph = robot.workspace().spot("graph").ok_or("no graph")?;
    // A little farther away, all of it has room.
    robot.scroll(graph.center(), 4.0);
    // A right click opens the list where the node shall be.
    robot.right_click(graph.left_top() + vec2(40.0, 50.0));
    robot.wait(2);
    robot.wait(20);
    robot.save_picture(&name("05-list"))?;
    robot.write_text("touch");
    robot.save_picture(&name("06-search"))?;
    robot.press(Key::Enter, Modifiers::NONE);
    robot.wait(2);
    let touch = robot.workspace().nodes.newest().ok_or("no event")?;
    let at = robot.spot(&format!("leave {touch} then"))?;
    robot.point(at);
    robot.button(true);
    for step in 1..=6 {
        robot.point(at + vec2(15.0, 3.0) * step as f32);
    }
    robot.save_picture(&name("07-wire"))?;
    robot.button(false);
    robot.wait(2);
    robot.wait(20);
    robot.save_picture(&name("08-what-fits"))?;
    let branch = robot.choose_node("if")?;
    // Who touches it? The name has to be "Ball".
    let from = format!("output {touch} other");
    let name_of = robot.wire_to_new(&from, vec2(60.0, 110.0), "name")?;
    let from = format!("output {name_of} result");
    let same = robot.wire_to_new(&from, vec2(60.0, 60.0), "is the same")?;
    robot.fill(&format!("{same} b"), "Ball")?;
    robot.connect(
        &format!("output {same} result"),
        &format!("input {branch} condition"),
    )?;
    let sound = robot.wire_to_new(
        &format!("leave {branch} yes"),
        vec2(70.0, -20.0),
        "play sound",
    )?;
    robot.fill(&format!("{sound} sound"), "coin")?;
    let from = format!("leave {sound} then");
    robot.wire_to_new(&from, vec2(60.0, 10.0), "remove object")?;
    robot.save_picture(&name("09-by-hand"))?;
    let tidy = robot.spot("tidy nodes")?;
    robot.click(tidy);
    robot.press(Key::F, Modifiers::NONE);
    robot.wait(20);
    robot.save_picture(&name("10-coin"))?;
    Ok(())
}

/// Several states of a running script.
fn playing(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    robot.workspace().open_nodes("scripts/ball.nodes.ron");
    robot.wait(3);
    let play = robot.spot("play")?;
    robot.click(play);
    robot.wait(20);
    robot.workspace().show = Some(Tab::Nodes);
    robot.wait(3);
    robot.hold_in_game(KeyCode::ArrowRight, true);
    robot.wait(20);
    robot.save_picture(&name("14-live"))?;
    let wire = robot.spot("output 5 result")?;
    robot.point(wire);
    robot.wait(40);
    robot.save_picture(&name("15-value"))?;
    robot.hold_in_game(KeyCode::ArrowRight, false);
    robot.workspace().stop();
    robot.wait(3);
    Ok(())
}

/// Something that only shows while it runs: the object is not there.
fn failing(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let cube = find_by_name(&robot.workspace().document, "Ground");
    let text = r#"(nodes: {
        1: (kind: "on frame", at: (0.0, 0.0), next: {"then": 2}),
        2: (kind: "object:look_at", at: (300.0, 0.0), with: {"place": From(3, "result")}),
        3: (kind: "object.position", at: (100.0, 120.0), with: {"object": From(4, "result")}),
        4: (kind: "find", at: (-100.0, 160.0), with: {"name": Text("Nobody")}),
    })"#;
    let file = robot
        .workspace()
        .new_script("broken", cube, ScriptLanguage::Nodes)
        .ok_or("no script")?;
    robot.workspace().change_nodes(&file, |graph| {
        *graph = real_script::nodes::Graph::read(text)?;
        Ok(())
    })?;
    robot.workspace().start();
    robot.wait(10);
    robot.workspace().show = Some(Tab::Nodes);
    robot.wait(3);
    let graph = robot.workspace().spot("graph").ok_or("no graph")?;
    robot.point(graph.left_bottom() + vec2(200.0, -60.0));
    robot.wait(20);
    robot.save_picture(&name("16-stopped"))?;
    // The console leads to the node.
    robot.workspace().show = Some(Tab::Console);
    robot.wait(12);
    robot.save_picture(&name("16-console"))?;
    let message = robot.spot("node of message")?;
    robot.click(message);
    robot.wait(12);
    robot.save_picture(&name("16-shown"))?;
    robot.workspace().stop();
    robot.workspace().show = Some(Tab::Nodes);
    robot.wait(3);
    Ok(())
}

/// Menus, functions, frames and the script as text.
fn more(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let node = robot.spot("node 1")?;
    robot.right_click(node + vec2(0.0, -8.0));
    robot.wait(12);
    robot.save_picture(&name("11-menu"))?;
    robot.press(Key::Escape, Modifiers::NONE);
    robot.wait(12);
    let add = robot.spot("add to functions")?;
    robot.click(add);
    robot.wait(12);
    robot.save_picture(&name("12-function"))?;
    robot.command(Key::Z);
    robot.wait(3);
    let text = robot.spot("nodes as text")?;
    robot.click(text);
    robot.wait(12);
    robot.save_picture(&name("13-text"))?;
    let text = robot.spot("text Markdown")?;
    robot.click(text);
    robot.wait(12);
    robot.save_picture(&name("18-markdown"))?;
    let text = robot.spot("nodes as text")?;
    robot.click(text);
    robot.wait(3);
    markdown(robot, folder)
}

/// What an AI wrote is pasted, corrected and turned into nodes.
fn markdown(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let before = robot.workspace().nodes.file.clone();
    let made = robot
        .workspace()
        .new_script("door", None, ScriptLanguage::Nodes);
    let file = made.ok_or("no script")?;
    robot.workspace().change_nodes(&file, |graph| {
        *graph = Default::default();
        Ok(())
    })?;
    robot.wait(12);
    robot.save_picture(&name("18-first-steps"))?;
    let button = robot.spot("let an ai write it")?;
    robot.click(button);
    robot.wait(12);
    robot.save_picture(&name("18-markdown-empty"))?;
    let button = robot.spot("copy for an ai")?;
    robot.click(button);
    robot.wait(12);
    robot.save_picture(&name("18-markdown-copied"))?;
    let text = robot.spot("markdown")?;
    robot.click(text);
    let example = real_script::nodes::EXAMPLE;
    let wrong = example
        .replace("glide(", "glid(")
        .replace("sound:", "sond:");
    robot.frame(vec![egui::Event::Paste(wrong)], None);
    robot.wait(12);
    robot.save_picture(&name("18-markdown-wrong"))?;
    let line = robot.spot("wrong line")?;
    robot.click(line);
    robot.wait(12);
    robot.save_picture(&name("18-markdown-line"))?;
    let text = robot.spot("markdown")?;
    robot.click(text);
    robot.command(Key::A);
    robot.frame(vec![egui::Event::Paste(example.into())], None);
    robot.wait(12);
    robot.save_picture(&name("18-markdown-right"))?;
    let button = robot.spot("make nodes")?;
    robot.click(button);
    robot.wait(20);
    robot.save_picture(&name("18-markdown-made"))?;
    let read = |robot: &mut Robot| {
        let workspace = robot.workspace();
        let catalogue = workspace.node_catalogue();
        let graph = workspace.change_nodes(&file, |graph| Ok(graph.clone()));
        graph.map(|graph| (graph.nodes.len(), write_markdown(&graph, &catalogue, &file)))
    };
    let (count, now) = read(robot)?;
    println!(
        "markdown made {count} nodes, the same: {}",
        now.eq_ignore_ascii_case(example)
    );
    let middle = robot.workspace().nodes.rect.center();
    robot.point(middle);
    robot.command(Key::Z);
    robot.wait(5);
    println!("after undo there are {} nodes", read(robot)?.0);
    robot.command(Key::Y);
    robot.wait(5);
    println!("after redo there are {} nodes", read(robot)?.0);
    let text = robot.spot("nodes as text")?;
    robot.click(text);
    if let Some(before) = before {
        robot.workspace().open_nodes(&before);
    }
    robot.wait(5);
    Ok(())
}

/// Many copies of the same nodes, and how long a frame of the editor takes.
fn large(robot: &mut Robot, folder: &Path) -> Done {
    let name = |what: &str| folder.join(format!("{what}.png"));
    let file = robot
        .workspace()
        .new_script("large", None, ScriptLanguage::Nodes)
        .ok_or("no script")?;
    robot.workspace().change_nodes(&file, |graph| {
        let part = graph.clone();
        let step = part.nodes.keys().max().copied().unwrap_or(0);
        for copy in 1..84u32 {
            let by = ((copy % 7) as f32 * 1300.0, (copy / 7) as f32 * 420.0);
            for (id, node) in &part.nodes {
                let mut node = node.clone();
                node.at = (node.at.0 + by.0, node.at.1 + by.1);
                for input in node.inputs.values_mut() {
                    if let real_script::nodes::Input::From(from, _) = input {
                        *from += step * copy;
                    }
                }
                for next in node.then.values_mut() {
                    *next += step * copy;
                }
                graph.nodes.insert(id + step * copy, node);
            }
            for frame in &part.frames {
                let mut frame = frame.clone();
                frame.at = (frame.at.0 + by.0, frame.at.1 + by.1);
                graph.frames.push(frame);
            }
        }
        Ok(())
    })?;
    robot.workspace().show = Some(Tab::Nodes);
    robot.wait(5);
    let measure = |robot: &mut Robot, what: &str| {
        let mut times: Vec<f64> = (0..60)
            .map(|_| {
                let begin = std::time::Instant::now();
                robot.wait(1);
                begin.elapsed().as_secs_f64() * 1000.0
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{what}: {:.2} ms in the middle, {:.2} ms at worst",
            times[30], times[59]
        );
    };
    measure(robot, "504 nodes, some in view");
    let graph = robot.spot("graph")?;
    robot.point(graph);
    robot.press(Key::F, Modifiers::NONE);
    robot.wait(12);
    robot.save_picture(&name("17-large"))?;
    measure(robot, "504 nodes, all in view");
    // Dragging changes something in every frame.
    let node = robot.spot("node 1")?;
    robot.point(node);
    robot.button(true);
    let mut worst: f64 = 0.0;
    for step in 0..40 {
        let begin = std::time::Instant::now();
        robot.point(node + vec2(step as f32, step as f32 * 0.5));
        worst = worst.max(begin.elapsed().as_secs_f64() * 1000.0);
    }
    robot.button(false);
    println!("504 nodes, one is dragged: {worst:.2} ms at worst");
    let begin = std::time::Instant::now();
    robot.wait(1);
    println!(
        "  and written: {:.2} ms",
        begin.elapsed().as_secs_f64() * 1000.0
    );
    robot.workspace().show = Some(Tab::Scene);
    robot.wait(5);
    measure(robot, "the scene instead");
    Ok(())
}

fn sizes(robot: &mut Robot, folder: &Path) -> Done {
    for size in PANEL_SIZES {
        robot.size = size;
        robot.workspace().open_nodes("scripts/coin.nodes.ron");
        robot.wait(12);
        let graph = robot.spot("graph")?;
        robot.point(graph);
        robot.press(Key::F, Modifiers::NONE);
        let add = robot.spot("add node")?;
        robot.wait(12);
        robot.save_picture(&folder.join(format!("20-{}.png", size.0)))?;
        if let Some(menu) = robot.workspace().spot("view menu") {
            robot.click(menu.center());
            robot.wait(12);
            robot.save_picture(&folder.join(format!("20-{}-menu.png", size.0)))?;
            robot.press(Key::Escape, Modifiers::NONE);
            robot.wait(3);
        }
        robot.click(add);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("21-{}-list.png", size.0)))?;
        robot.press(Key::Escape, Modifiers::NONE);
        let text = robot.workspace().spot("nodes as text");
        if let Some(text) = text {
            robot.click(text.center());
            robot.wait(12);
            robot.save_picture(&folder.join(format!("22-{}-text.png", size.0)))?;
            let markdown = robot.spot("text Markdown")?;
            robot.click(markdown);
            robot.wait(12);
            robot.save_picture(&folder.join(format!("22-{}-markdown.png", size.0)))?;
            robot.click(text.center());
        }
    }
    robot.size = SIZE;
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("project-{}-nodes", std::process::id()));
    robot
        .editor
        .create(&project, &Recipe::new("Nodes", Kind::ThreeD, Game::Empty));
    robot.wait(3);
    let name = |what: &str| folder.join(format!("{what}.png"));
    robot.workspace().show = Some(Tab::Nodes);
    robot.wait(3);
    robot.save_picture(&name("01-nothing"))?;
    let ball = find_by_name(&robot.workspace().document, "Ball");
    robot
        .workspace()
        .new_script("ball", ball, ScriptLanguage::Nodes)
        .ok_or("no script")?;
    robot.wait(4);
    robot.save_picture(&name("02-first"))?;
    let variable = robot.spot("variable speed")?;
    robot.click(variable);
    robot.wait(2);
    robot.save_picture(&name("03-variable"))?;
    coin(robot, folder)?;
    more(robot, folder)?;
    playing(robot, folder)?;
    failing(robot, folder)?;
    sizes(robot, folder)?;
    large(robot, folder)
}
