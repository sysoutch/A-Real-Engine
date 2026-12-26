//! A small game whose scripts are all made with the mouse: a player, a coin, a
//! door, a platform and points. Then it is played.

use std::path::Path;

use egui::{vec2, Key, Modifiers};
use real_engine::prelude::{KeyCode, Name, Transform, Vec3};

use super::nodes::{empty_script, Done};
use super::{Robot, SIZE};
use crate::export::Target;
use crate::templates::{Game, Kind, Language, Platform, Recipe};
use crate::workspace::Tab;

/// What the scripts belong to. The rest comes from the empty project.
const OBJECTS: &str = r#"(version: 1, entities: [
    (name: "Player", components: {
        "Transform": (translation: (-3.0, 0.5, 2.0)), "MeshRenderer": (mesh: "sphere"),
        "Collider": (shape: Sphere(radius: 0.5)), "RigidBody": (kind: Kinematic) }),
    (name: "Coin", components: {
        "Transform": (translation: (0.0, 0.6, 2.0), scale: (0.6, 0.6, 0.6)),
        "MeshRenderer": (mesh: "sphere"),
        "Collider": (shape: Sphere(radius: 0.5), sensor: true) }),
    (name: "Door", components: {
        "Transform": (translation: (3.0, 1.0, -1.0), scale: (1.5, 2.0, 0.3)),
        "MeshRenderer": (mesh: "cube") }),
    (name: "Lift", components: {
        "Transform": (translation: (-2.0, 2.0, -3.0), scale: (2.0, 0.3, 1.0)),
        "MeshRenderer": (mesh: "cube") }),
    (name: "Points", components: {
        "UiElement": (anchor: TopLeft, position: (24.0, 24.0)),
        "UiText": (text: "Points: 0", size: 30.0, outline: 2.0) }),
])"#;

impl Robot {
    /// Cleans up and shows everything, so that there is room for more.
    fn make_room(&mut self) -> Done {
        let tidy = self.spot("tidy nodes")?;
        self.click(tidy);
        let graph = self.workspace().spot("graph").ok_or("no graph")?;
        self.point(graph.left_bottom() + vec2(300.0, -60.0));
        self.press(Key::F, Modifiers::NONE);
        self.wait(15);
        Ok(())
    }

    /// Lets go of a wire in the empty space, and takes what is offered.
    fn wire(&mut self, from: &str, words: &str) -> Result<u32, String> {
        let at = self.spot(from)?;
        let graph = self.workspace().spot("graph").ok_or("no graph")?;
        self.drag(at, graph.left_bottom() + vec2(300.0, -60.0));
        self.wait(1);
        let id = self
            .choose_node(words)
            .map_err(|problem| format!("{from}: {problem}"))?;
        self.make_room()?;
        Ok(id)
    }

    /// An event, from the list that a right click opens.
    fn event(&mut self, words: &str) -> Result<u32, String> {
        let graph = self.workspace().spot("graph").ok_or("no graph")?;
        self.right_click(graph.left_bottom() + vec2(300.0, -60.0));
        self.wait(2);
        let id = self.choose_node(words)?;
        self.make_room()?;
        Ok(id)
    }

    /// Types a place into its three fields.
    fn fill_place(&mut self, socket: &str, place: [f32; 3]) -> Done {
        for (axis, value) in place.iter().enumerate() {
            self.spot(&format!("field {socket}"))?;
            let rect = self.workspace().spot(&format!("field {socket}"));
            let rect = rect.ok_or("no field")?;
            let x = rect.left() + rect.width() * (axis as f32 + 0.5) / 3.0;
            self.click(egui::pos2(x, rect.center().y));
            self.command(Key::A);
            self.write_text(&value.to_string());
            self.press(Key::Enter, Modifiers::NONE);
            self.wait(1);
        }
        Ok(())
    }

    fn place_of(&mut self, name: &str) -> Option<Vec3> {
        let world = &mut self.workspace().shown().app.world;
        let mut all = world.query::<(&Name, &Transform)>();
        let mut all = all.iter(world);
        let found = all.find(|(known, _)| known.as_str() == name);
        found.map(|(_, at)| at.translation)
    }
}

fn player(robot: &mut Robot) -> Done {
    empty_script(robot, "player", "Player")?;
    let frame = robot.event("every frame")?;
    let moves = robot.wire(&format!("leave {frame} then"), "move")?;
    let far = robot.wire(&format!("input {moves} by"), "place times")?;
    robot.wire(&format!("input {far} place"), "direction from the player")?;
    let speed = robot.wire(&format!("input {far} by"), "multiply")?;
    robot.fill(&format!("{speed} b"), "5")?;
    robot.connect(
        &format!("output {frame} seconds"),
        &format!("input {speed} a"),
    )?;
    robot.make_room()?;

    let add = robot.spot("add to variables")?;
    robot.click(add);
    robot.wait(2);
    // The name can be typed at once.
    robot.write_text("points");
    robot.press(Key::Enter, Modifiers::NONE);
    robot.wait(2);
    let told = robot.event("when told")?;
    robot.fill(&format!("{told} message"), "got_coin")?;
    let more = robot.wire(&format!("leave {told} then"), "change points")?;
    let show = robot.wire(&format!("leave {more} then"), "set text")?;
    let label = robot.wire(&format!("input {show} object"), "find an object")?;
    robot.fill(&format!("{label} name"), "Points")?;
    let words = robot.wire(&format!("input {show} value"), "join")?;
    robot.fill(&format!("{words} a"), "Points: ")?;
    robot.wire(&format!("input {words} b"), "get points")?;
    Ok(())
}

fn coin(robot: &mut Robot) -> Done {
    empty_script(robot, "coin", "Coin")?;
    let touch = robot.event("when touched")?;
    let tell = robot.wire(&format!("leave {touch} then"), "send a message")?;
    robot.fill(&format!("{tell} message"), "got_coin")?;
    robot.connect(
        &format!("output {touch} other"),
        &format!("input {tell} object"),
    )?;
    robot.wire(&format!("leave {tell} then"), "remove object")?;
    Ok(())
}

fn door(robot: &mut Robot) -> Done {
    empty_script(robot, "door", "Door")?;
    let frame = robot.event("every frame")?;
    let all = robot.wire(&format!("leave {frame} then"), "if")?;
    let none = robot.wire(&format!("input {all} condition"), "is the same")?;
    robot.fill(&format!("{none} b"), "0")?;
    let left = robot.wire(&format!("input {none} a"), "how many")?;
    let coins = robot.wire(&format!("input {left} list"), "find all")?;
    robot.fill(&format!("{coins} name"), "Coin")?;
    let open = robot.wire(&format!("leave {all} yes"), "move towards")?;
    robot.fill_place(&format!("{open} place"), [3.0, 3.5, -1.0])
}

fn platform(robot: &mut Robot) -> Done {
    empty_script(robot, "lift", "Lift")?;
    let begin = robot.event("when it starts")?;
    let ends = [[-2.0, 2.0, -3.0], [2.0, 2.0, -3.0]];
    let there = robot.wire(&format!("leave {begin} then"), "change smoothly")?;
    let back = robot.wire(&format!("leave {there} done"), "change smoothly")?;
    for (glide, from, to) in [(there, 0, 1), (back, 1, 0)] {
        let moves = robot.wire(&format!("leave {glide} each"), "set position")?;
        let way = robot.wire(&format!("input {moves} value"), "between two places")?;
        robot.fill_place(&format!("{way} a"), ends[from])?;
        robot.fill_place(&format!("{way} b"), ends[to])?;
        robot.connect(
            &format!("output {glide} part"),
            &format!("input {way} part"),
        )?;
        robot.make_room()?;
    }
    robot.connect(&format!("leave {back} done"), &format!("enter {there}"))
}

/// The game made by mouse, and Jump and run made of nodes, as finished games for
/// this computer and for browsers.
pub fn exports(robot: &mut Robot, folder: &Path) -> Done {
    tour(robot, folder)?;
    let export = |robot: &mut Robot, name: &str| -> Done {
        for (target, place) in [(Target::Web, "web"), (Target::HERE, Target::HERE.name())] {
            let place = folder.join(place).join(name);
            std::fs::create_dir_all(&place).map_err(|problem| problem.to_string())?;
            let made = robot.workspace().export_to(target, &place)?;
            println!("{}: {}", made.program().display(), made.summary());
        }
        Ok(())
    };
    export(robot, "by_mouse")?;
    // The same scripts, once written as Markdown and read again.
    let catalogue = robot.workspace().node_catalogue();
    for name in ["player", "coin", "door", "lift"] {
        let file = format!("scripts/{name}.nodes.ron");
        robot.workspace().change_nodes(&file, |graph| {
            let text = crate::nodes::write_markdown(graph, &catalogue, &file);
            let made = crate::nodes::read_markdown(&text, &catalogue);
            *graph = made.map_err(|problems| format!("{problems:?}"))?.graph;
            Ok(())
        })?;
    }
    robot.wait(3);
    export(robot, "by_markdown")?;
    for (name, kind) in [("run_2d", Kind::TwoD), ("run_3d", Kind::ThreeD)] {
        let mut recipe = Recipe::new(name, kind, Game::Platformer);
        recipe.language = Language::Nodes;
        recipe.platforms = vec![Platform::Desktop, Platform::Web, Platform::Mobile];
        robot.editor.create(&folder.join(name), &recipe);
        robot.wait(10);
        export(robot, name)?;
    }
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Done {
    robot.size = (2560, 1440);
    let project = folder.join("game");
    let recipe = Recipe::new("Nodes game", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    let objects = real_scene::Scene::from_ron(&format!("#![enable(implicit_some)]\n{OBJECTS}"))
        .map_err(|problem| problem.to_string())?;
    robot.workspace().document.insert(&objects, None);
    robot.wait(3);
    type Make = fn(&mut Robot) -> Done;
    let scripts: [(&str, Make); 4] = [
        ("player", player),
        ("coin", coin),
        ("door", door),
        ("lift", platform),
    ];
    let mut problems: Vec<String> = Vec::new();
    for (name, make) in scripts {
        let done = make(robot);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("30-{name}.png")))?;
        if let Err(problem) = done {
            problems.push(format!("{name}: {problem}"));
            continue;
        }
        let file = format!("scripts/{name}.nodes.ron");
        let before = std::fs::read_to_string(project.join(&file)).map_err(|e| e.to_string())?;
        // Taking everything back and doing it again loses nothing.
        let mut steps = 0;
        loop {
            robot.command(Key::Z);
            let now = std::fs::read_to_string(project.join(&file)).unwrap_or_default();
            steps += 1;
            if steps > 100 || !now.contains("nodes: {\n") {
                break;
            }
        }
        for _ in 0..steps {
            robot.command(Key::Y);
        }
        let after = std::fs::read_to_string(project.join(&file)).unwrap_or_default();
        println!(
            "{name}: {steps} steps back and forth, the same: {}",
            before == after
        );
        if before != after {
            problems.push(format!(
                "{name} is not the same after undo:\n{before}\n{after}"
            ));
        }
    }
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    robot.command(Key::S);
    robot.size = SIZE;
    let play = robot.spot("play")?;
    robot.click(play);
    robot.wait(30);
    let lift = robot.place_of("Lift").ok_or("no lift")?;
    robot.workspace().show = Some(Tab::Game);
    robot.hold_in_game(KeyCode::ArrowRight, true);
    robot.wait(25);
    robot.save_picture(&folder.join("31-before.png"))?;
    robot.wait(60);
    robot.hold_in_game(KeyCode::ArrowRight, false);
    robot.wait(60);
    robot.save_picture(&folder.join("32-after.png"))?;
    let [player, door, now] = ["Player", "Door", "Lift"].map(|name| robot.place_of(name));
    let coin = robot.place_of("Coin");
    println!("lift {lift} then {now:?}, player {player:?}, coin {coin:?}, door {door:?}");
    let is_right = coin.is_none()
        && player.is_some_and(|at| at.x > 0.0)
        && door.is_some_and(|at| at.y > 3.0)
        && now.is_some_and(|at| at != lift);
    robot.workspace().stop();
    match is_right {
        true => Ok(()),
        false => Err("the game does not play as it should".into()),
    }
}
