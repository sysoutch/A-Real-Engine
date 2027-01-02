//! The pictures and clips of the guide about scripts made of nodes.

use std::path::Path;

use egui::{pos2, vec2, Color32, Key, Modifiers, Pos2, Stroke, Vec2};
use real_engine::prelude::KeyCode;
use real_engine::render::Film;

use super::nodes::{empty_script, Done};
use super::Robot;
use crate::panels::find_by_name;
use crate::scripts::ScriptLanguage;
use crate::templates::{Game, Kind, Recipe};
use crate::workspace::Tab;

/// The arrow of a mouse, for clips that show how something is done.
pub(super) fn paint_mouse(context: &egui::Context, at: Pos2, held: bool) {
    let layer = egui::LayerId::new(egui::Order::Debug, egui::Id::unique("mouse of the clip"));
    let painter = context.layer_painter(layer);
    if held {
        painter.circle_filled(at, 13.0, Color32::from_white_alpha(50));
    }
    let point = |x: f32, y: f32| at + vec2(x, y) * 1.25;
    // Two parts, because only convex shapes are filled.
    let head = vec![
        point(0.0, 0.0),
        point(0.0, 16.0),
        point(4.0, 12.5),
        point(11.0, 11.5),
    ];
    let tail = vec![
        point(4.0, 11.0),
        point(7.0, 18.5),
        point(9.6, 17.4),
        point(6.6, 10.4),
    ];
    let line = Stroke::new(1.6, Color32::BLACK);
    for shape in [&tail, &head] {
        painter.add(egui::Shape::convex_polygon(
            shape.clone(),
            Color32::WHITE,
            line,
        ));
    }
    painter.add(egui::Shape::convex_polygon(
        tail,
        Color32::WHITE,
        Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        head,
        Color32::WHITE,
        Stroke::NONE,
    ));
}

/// Films what a hand does.
struct Hand<'a> {
    robot: &'a mut Robot,
    film: Film,
}

impl Hand<'_> {
    fn picture(&mut self) -> Done {
        let picture = self.robot.picture()?;
        self.film.add(picture)
    }

    fn rest(&mut self, frames: u32) -> Done {
        for _ in 0..frames {
            self.robot.wait(1);
            self.picture()?;
        }
        Ok(())
    }

    fn glide(&mut self, to: Pos2, frames: u32) -> Done {
        let from = self.robot.pointer;
        for frame in 1..=frames {
            let part = frame as f32 / frames as f32;
            let part = part * part * (3.0 - 2.0 * part);
            self.robot.point(from + (to - from) * part);
            self.picture()?;
        }
        Ok(())
    }

    fn click(&mut self, name: &str) -> Done {
        let at = self.robot.spot(name)?;
        self.glide(at, 14)?;
        self.robot.hand = Some(true);
        self.picture()?;
        self.robot.click(at);
        self.robot.hand = Some(false);
        self.rest(4)
    }

    fn letters(&mut self, words: &str) -> Done {
        for letter in words.chars() {
            self.robot.write_text(&letter.to_string());
            self.rest(2)?;
        }
        self.rest(8)
    }

    /// Drags a wire into the empty space and chooses what comes there.
    fn wire(&mut self, from: &str, by: Vec2, words: &str) -> Result<u32, String> {
        let at = self.robot.spot(from)?;
        self.glide(at, 14)?;
        self.robot.hand = Some(true);
        self.robot.button(true);
        self.rest(2)?;
        self.glide(at + by, 18)?;
        self.robot.button(false);
        self.robot.hand = Some(false);
        self.rest(8)?;
        self.choose_node(words)
    }

    fn choose_node(&mut self, words: &str) -> Result<u32, String> {
        self.letters(words)?;
        self.robot.press(Key::Enter, Modifiers::NONE);
        self.rest(8)?;
        let made = self.robot.workspace().nodes.newest();
        made.ok_or_else(|| format!("no node came from {words}"))
    }
}

pub(super) fn pictures(robot: &mut Robot, folder: &Path) -> Done {
    robot.size = (1700, 1060);
    robot.scale = 1.3;
    robot.make(folder, &Recipe::new("Coins", Kind::ThreeD, Game::Empty))?;
    let ball = find_by_name(&robot.workspace().document, "Ball");
    let script = |robot: &mut Robot, name: &str, owner| {
        let made = robot
            .workspace()
            .new_script(name, owner, ScriptLanguage::Nodes);
        made.ok_or("no script")
    };
    script(robot, "ball", ball)?;
    robot.wait(20);
    robot.save_picture(&folder.join("first.png"))?;

    // A coin, from nothing.
    empty_script(robot, "coin", "Box")?;
    let graph = robot.workspace().spot("graph").ok_or("no graph")?;
    robot.point(graph.center());
    robot.hand = Some(false);
    robot.wait(20);
    let clip = Film::new(&folder.join("by-mouse.mkv"), robot.pixels())?;
    let mut film = Hand { robot, film: clip };
    film.rest(10)?;
    let begin = graph.left_top() + vec2(60.0, 70.0);
    film.glide(begin, 16)?;
    film.robot.right_click(begin);
    film.rest(10)?;
    let touch = film.choose_node("touch")?;
    let sound = film.wire(&format!("leave {touch} then"), vec2(90.0, 50.0), "play")?;
    film.click(&format!("field {sound} sound"))?;
    film.letters("coin")?;
    film.robot.press(Key::Enter, Modifiers::NONE);
    film.rest(6)?;
    film.wire(&format!("leave {sound} then"), vec2(80.0, 50.0), "remove")?;
    film.glide(graph.center_bottom() - vec2(0.0, 60.0), 16)?;
    film.rest(40)?;
    film.film.finish()?;
    robot.hand = None;

    // The list, on its own.
    robot.right_click(graph.left_top() + vec2(300.0, 60.0));
    robot.wait(20);
    robot.spot("node search")?;
    robot.save_picture(&folder.join("list.png"))?;
    robot.press(Key::Escape, Modifiers::NONE);
    robot.wait(12);
    let text = robot.spot("nodes as text")?;
    robot.click(text);
    robot.point(graph.left_bottom() + vec2(100.0, -80.0));
    robot.press(Key::F, Modifiers::NONE);
    robot.wait(20);
    robot.save_picture(&folder.join("text.png"))?;
    let text = robot.spot("nodes as text")?;
    robot.click(text);

    // Markdown from an assistant, and what it became.
    let made = robot
        .workspace()
        .new_script("door", None, crate::scripts::ScriptLanguage::Nodes);
    let door = made.ok_or("no script")?;
    robot.workspace().change_nodes(&door, |graph| {
        *graph = Default::default();
        Ok(())
    })?;
    robot.wait(12);
    let button = robot.spot("let an ai write it")?;
    robot.click(button);
    robot.wait(12);
    let text = robot.spot("markdown")?;
    robot.click(text);
    let markdown = real_script::nodes::EXAMPLE.to_string();
    robot.frame(vec![egui::Event::Paste(markdown)], None);
    robot.wait(12);
    let button = robot.spot("make nodes")?;
    robot.click(button);
    robot.wait(20);
    robot.save_picture(&folder.join("markdown.png"))?;
    let text = robot.spot("text Lua")?;
    robot.click(text);
    let text = robot.spot("nodes as text")?;
    robot.click(text);

    // Wires light up while the game plays.
    robot.workspace().open_nodes("scripts/ball.nodes.ron");
    robot.wait(3);
    robot.workspace().start();
    robot.wait(10);
    robot.workspace().show = Some(Tab::Nodes);
    robot.point(pos2(graph.center().x, graph.bottom() - 20.0));
    robot.wait(20);
    let mut live = Film::new(&folder.join("live.mkv"), robot.pixels())?;
    for frame in 0..150 {
        let (left, right) = ((60..95).contains(&frame), (15..50).contains(&frame));
        robot.hold_in_game(KeyCode::ArrowRight, right);
        robot.hold_in_game(KeyCode::ArrowLeft, left);
        robot.wait(1);
        live.add(robot.picture()?)?;
    }
    live.finish()?;
    robot.workspace().stop();
    robot.wait(2);
    Ok(())
}
