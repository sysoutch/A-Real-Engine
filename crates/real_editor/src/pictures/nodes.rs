//! Scripts made of nodes: made with the mouse as someone would who cannot write
//! code, and looked at in all states and window sizes.

use std::path::Path;

use egui::{vec2, Event, Key, Modifiers};

use super::Robot;
use crate::panels::find_by_name;
use crate::scripts::ScriptLanguage;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Tab;

type Done = Result<(), String>;

impl Robot {
    pub(super) fn write_text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())], None);
        self.wait(1);
    }

    pub(super) fn press(&mut self, key: Key, modifiers: Modifiers) {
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

    fn command(&mut self, key: Key) {
        self.press(key, Modifiers::COMMAND | Modifiers::CTRL);
    }

    /// Drags a wire from a socket into the empty space, and chooses the node
    /// that is wanted there. Returns the number of the new node.
    fn wire_to_new(&mut self, from: &str, by: egui::Vec2, words: &str) -> Result<u32, String> {
        let at = self.spot(from)?;
        self.drag(at, at + by);
        self.wait(1);
        self.choose(words)
    }

    fn choose(&mut self, words: &str) -> Result<u32, String> {
        self.spot("node search")?;
        self.write_text(words);
        self.press(Key::Enter, Modifiers::NONE);
        self.wait(2);
        let nodes = self.workspace().nodes.newest();
        nodes.ok_or_else(|| format!("no node came from {words:?}"))
    }

    fn connect(&mut self, from: &str, to: &str) -> Done {
        let (from, to) = (self.spot(from)?, self.spot(to)?);
        self.drag(from, to);
        Ok(())
    }

    /// Types something into the field of a socket.
    fn fill(&mut self, socket: &str, text: &str) -> Done {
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
fn empty_script(robot: &mut Robot, name: &str, owner: &str) -> Done {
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
    let branch = robot.choose("if")?;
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
    Ok(())
}
