//! The pictures and the frames of the clips in the guides, one part per
//! guide. `python tools/docs_pictures.py` of A-Real-Engine-Website takes
//! them and puts them there.

use std::path::Path;

use egui::Pos2;
use real_engine::prelude::{GlobalTransform, Input, KeyCode, Name, SkyPreset, Vec3, WindowState};
use real_engine::render::{ArtStyle, Film, Image, Look, LookPreset, Quality, QualityLevel};
use real_runtime::AssetKind;
use real_scene::{RawValue, Scene};
use serde_json::{json, Value};

use super::{copy_folder, Robot, PLAY_FRAMES, SETTLE};
use crate::assistant::{call, note, Outcome, State};
use crate::export::Target;
use crate::panels::find_by_name;
use crate::scripts::ScriptLanguage;
use real_physics::Velocity;

use crate::templates::{Angle, Camera, Game, Kind, Platform, Recipe};
use crate::workspace::{Action, Dialog, Next, Tab};

type Done = Result<(), String>;

/// The editor's window in points. Small, so that its texts can still be read
/// in the column of a guide.
const WINDOW: (u32, u32) = (1200, 720);
const SHARP: f32 = 1.6;
/// Clips of the game have this size, and half as many pictures a second as
/// the game itself.
const CLIP: (u32, u32) = (1280, 720);

type Part = fn(&mut Robot, &Path) -> Done;

const PARTS: [(&str, Part); 20] = [
    ("projects", projects),
    ("assistant", assistant),
    ("scripting", scripting),
    ("visual-scripting", super::nodes_guide::pictures),
    ("rust", rust),
    ("models", models),
    ("geometry-nodes", geometry_nodes),
    ("objects", objects),
    ("shaders", shaders),
    ("2d", two_d),
    ("sprites", sprites),
    ("fake-3d", fake_3d),
    ("fake-3d-scene", super::fake_scene::guide),
    ("tiles", tiles),
    ("animation", animation),
    ("landscape", landscape),
    ("shadows", shadows),
    ("walking", walking),
    ("cameras", cameras),
    ("interface", interface),
];

/// The same chest three times: as usual, without a shadow, and only its shadow.
fn shadows(robot: &mut Robot, folder: &Path) -> Done {
    let recipe = Recipe::new("Shadows", Kind::ThreeD, Game::Empty);
    robot.make(folder, &recipe)?;
    robot.empty_scene("chests")?;
    stage(robot)?;
    let chest = |name: &str, x: f32, casts: &str| {
        json!({ "kind": "Chest", "name": name, "position": [x, 0.0, 0.0], "rotation": [0.0, 20.0, 0.0],
                "components": {
                                "ObjectShadow": format!("(casts: {casts})") } })
    };
    let objects = json!([
        chest("Usual", -1.9, "Shadow"),
        chest("Without a shadow", 0.0, "Nothing"),
        chest("Only its shadow", 1.9, "OnlyShadow"),
    ]);
    robot.tool("objects_create", json!({ "objects": objects }))?;
    let view = &mut robot.workspace().camera;
    view.turn_to(-0.55, -0.5);
    view.look_at(Vec3::new(0.0, 0.2, 0.0), 1.9);
    let chosen = find_by_name(&robot.workspace().document, "Only its shadow");
    robot.workspace().select(chosen.ok_or("no chest")?, false);
    // Without arrows in front of the shadow.
    robot.workspace().tool = crate::gizmo::Tool::Select;
    robot.wait(PLAY_FRAMES);
    robot.save_picture(&folder.join("object-shadow.png"))
}

/// Takes the pictures of one guide, or of all without a name.
pub fn tour(robot: &mut Robot, folder: &Path, only: &str) -> Done {
    robot.size = WINDOW;
    robot.scale = SHARP;
    let mut found = false;
    for (name, part) in PARTS {
        if only.is_empty() || only == name {
            found = true;
            part(robot, &folder.join(name))?;
        }
    }
    let names = || PARTS.map(|(name, _)| name).join(", ");
    found
        .then_some(())
        .ok_or_else(|| format!("no guide has pictures as `{only}`. Known: {}", names()))
}

impl Robot {
    /// Uses a tool of the assistant, which is the shortest way to set a scene.
    pub(super) fn tool(&mut self, name: &str, arguments: Value) -> Result<String, String> {
        let answer = call(&mut self.editor, &mut State::default(), name, &arguments)
            .map_err(|error| format!("{name}: {error}"))?;
        self.wait(1);
        Ok(match answer {
            Outcome::Done(text) => text,
            _ => String::new(),
        })
    }

    pub(super) fn make(&mut self, folder: &Path, recipe: &Recipe) -> Done {
        let project = folder.join(format!("projects-{}", std::process::id()));
        self.editor.create(&project.join(&recipe.name), recipe);
        self.wait(3);
        match &self.editor.workspace {
            Some(_) => Ok(()),
            None => Err(format!("{:?}", self.editor.hub.problem)),
        }
    }

    fn coin_rush(&mut self, folder: &Path) -> Done {
        let project = folder.join(format!("projects-{}/Coin rush", std::process::id()));
        copy_folder(Path::new("games/coin_rush"), &project).map_err(|error| error.to_string())?;
        self.editor.open(&project);
        self.wait(3);
        Ok(())
    }

    /// A scene with nothing but a camera and a light.
    fn empty_scene(&mut self, name: &str) -> Done {
        self.tool("scene_new", json!({ "name": name, "unsaved": "discard" }))?;
        for made in ["Ground", "Cube", "Ball", "Box", "Box", "Scenery"] {
            if let Some(id) = find_by_name(&self.workspace().document, made) {
                self.workspace().select(id, false);
                self.workspace().run(Action::Delete);
            }
        }
        // New scenes are as light as it is outside, and pictures would be dark in the evening.
        let day = json!({ "time": "Day", "season": "Summer", "weather": "Fair" });
        self.tool("time_set", day)?;
        self.wait(1);
        Ok(())
    }

    fn write(&mut self, name: &str, text: &str) -> Done {
        self.workspace().project.write(name, text)?;
        self.workspace().refresh();
        Ok(())
    }

    pub(super) fn key(&mut self, key: KeyCode, down: bool) {
        let world = &mut self.workspace().shown().app.world;
        world.resource_mut::<Input>().set_key(key, down);
    }

    /// The interface of a game is laid out for the size it had last.
    pub(super) fn game_size(&mut self, (width, height): (u32, u32)) {
        let world = &mut self.workspace().shown().app.world;
        let mut window = world.resource_mut::<WindowState>();
        (window.width, window.height) = (width, height);
        self.workspace().shown().app.tick(1.0 / 60.0);
    }

    /// The running game as a clip, `<folder>.mkv`. `act` is called before each picture
    /// with its number.
    fn film_game(
        &mut self,
        folder: &Path,
        frames: u32,
        texts: bool,
        mut act: impl FnMut(&mut Robot, u32),
    ) -> Done {
        let mut film = Film::new(&folder.with_extension("mkv"), CLIP)?;
        for frame in 0..frames {
            act(self, frame);
            self.wait(if texts { 1 } else { 2 });
            if texts {
                self.game_size(CLIP);
            }
            film.add(self.game_picture(CLIP, texts)?)?;
        }
        film.finish()
    }

    /// The whole editor as a clip, `<folder>.mkv`.
    fn film_editor(
        &mut self,
        folder: &Path,
        frames: std::ops::Range<u32>,
        mut act: impl FnMut(&mut Robot, u32) -> Done,
    ) -> Done {
        let mut film = Film::new(&folder.with_extension("mkv"), self.pixels())?;
        for frame in frames {
            act(self, frame)?;
            self.wait(1);
            film.add(self.picture()?)?;
        }
        film.finish()
    }

    fn click_spot(&mut self, name: &str) -> Done {
        let at = self.spot(name)?;
        self.click(at);
        self.wait(SETTLE);
        Ok(())
    }
}

fn projects(robot: &mut Robot, folder: &Path) -> Done {
    // A few games to list, each with the picture of its scene.
    let place = folder.join(format!("projects-{}", std::process::id()));
    let games = [
        ("Crate mover", Game::Puzzle, Kind::ThreeD),
        ("Flat run", Game::Platformer, Kind::TwoD),
        ("Island racer", Game::Kart, Kind::ThreeD),
    ];
    for (name, game, kind) in games {
        let mut recipe = Recipe::new(name, kind, game);
        recipe.platforms = vec![Platform::Desktop, Platform::Web];
        robot.make(folder, &recipe)?;
        robot.wait(40);
        robot.save_picture(&folder.join("unused.png"))?;
        robot.workspace().go(Next::CloseProject);
        robot.wait(3);
    }
    // Not the folder of whoever takes the picture.
    robot.editor.hub.shown_as = Some((place.display().to_string(), r"C:\Games".into()));
    robot.point(Pos2::ZERO);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("hub.png"))?;

    // Driving, as the preset is made.
    let mut kart = Recipe::new("Kart", Kind::ThreeD, Game::Kart);
    kart.platforms = vec![Platform::Desktop];
    robot.make(folder, &kart)?;
    robot.workspace().start();
    robot.wait(PLAY_FRAMES);
    let road = crate::templates::kart::middle_of_road().along(LOOKS_AHEAD);
    let track: Vec<[f32; 2]> = road.iter().map(|(at, _)| [at.x, at.z]).collect();
    // The first places are behind the start.
    let mut corner = 3;
    robot.film_game(&folder.join("kart"), 400, true, |robot, frame| {
        // First through some of the cars.
        let press = match frame {
            25 => "Van",
            50 => "Color 2",
            75 => "Sports",
            100 => "Color 6",
            125 => "Drive",
            _ => "",
        };
        if !press.is_empty() {
            if let Err(problem) = robot.tap(press, CLIP) {
                log::error!("{problem}");
            }
        }
        if frame > 130 {
            drive(robot, &track, &mut corner)
        }
    })?;
    robot.workspace().stop();

    // A flight through the first rings.
    let mut flight = Recipe::new("Flying", Kind::ThreeD, Game::Flying);
    flight.platforms = vec![Platform::Desktop];
    robot.make(folder, &flight)?;
    robot.workspace().start();
    robot.wait(PLAY_FRAMES);
    let mut pilot = super::flying::Pilot::default();
    let mut film = Film::new(&folder.join("flying.mkv"), CLIP)?;
    for _ in 0..510 {
        pilot.fly_on(robot, 2);
        robot.game_size(CLIP);
        film.add(robot.game_picture(CLIP, true)?)?;
    }
    film.finish()?;
    robot.workspace().stop();

    // The same game with the buttons for fingers.
    let mut phone = Recipe::new("Phone game", Kind::ThreeD, Game::Platformer);
    phone.camera = Some(Camera::ThirdPerson);
    phone.angle = Some(Angle::Free);
    phone.platforms = vec![Platform::Mobile];
    robot.make(folder, &phone)?;
    robot.workspace().start();
    let world = &mut robot.workspace().shown().app.world;
    world.resource_mut::<Input>().touch_device = true;
    robot.wait(PLAY_FRAMES);
    robot.game_size((1688, 780));
    robot.save_game(&folder.join("phone.png"), (1688, 780), true)?;
    robot.workspace().stop();
    robot.wait(1);

    let mut result = robot
        .workspace()
        .export_to(Target::HERE, &folder.join("exported"));
    if let Ok(export) = &mut result {
        // An editor that was installed brings the licenses.
        export.notes.retain(|note| !note.contains("licenses.txt"));
        export.folder = r"C:\Games\Phone game".into();
    }
    robot.workspace().dialog = Some(Dialog::Exported(Box::new(result)));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("export.png"))
}

/// The project of the guide about Rust while it plays, with its own component
/// in the inspector. Only an editor that was built with the game knows it:
/// `cargo run -p lighthouse --example editor -- --shot <folder> "docs rust"`.
fn rust(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("projects-{}/Lighthouse", std::process::id()));
    copy_folder(Path::new("games/lighthouse/project"), &project)
        .map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    let gulls = find_by_name(&robot.workspace().document, "Gulls").ok_or("no gulls")?;
    robot.workspace().select(gulls, false);
    robot.show_models(folder)?;
    robot.workspace().start();
    robot.wait(400);
    robot.save_picture(&folder.join("rust-editor.png"))?;
    robot.workspace().stop();
    robot.wait(1);
    Ok(())
}

/// Turns sharper than this are a drift.
const DRIFTS: f32 = 0.5;

/// Places on the middle of the kart's road are this far apart.
const LOOKS_AHEAD: f32 = 5.0;
/// Where a bend begins that is too sharp for more than this speed.
const BENDS: f32 = 0.22;
const SLOW: f32 = 13.0;

/// Holds the keys that bring the kart to the next place on the track.
pub(super) fn drive(robot: &mut Robot, track: &[[f32; 2]], corner: &mut usize) {
    let world = &mut robot.workspace().shown().app.world;
    let mut karts = world.query::<(&Name, &GlobalTransform, Option<&Velocity>)>();
    let kart = karts
        .iter(world)
        .find(|(name, ..)| name.as_str() == "Player");
    let Some((_, place, moves)) = kart else {
        return;
    };
    let fast = moves.is_some_and(|moves| moves.linear.length() > SLOW);
    let (at, ahead) = (place.0.w_axis.truncate(), -place.0.z_axis.truncate());
    let target = |corner: usize| {
        let [x, z] = track[corner % track.len()];
        Vec3::new(x, at.y, z) - at
    };
    if target(*corner).length() < 5.0 {
        *corner += 1;
    }
    let turn = ahead.cross(target(*corner).normalize()).y;
    robot.key(KeyCode::KeyW, !fast || turn.abs() < BENDS);
    robot.key(KeyCode::KeyA, turn > 0.08);
    robot.key(KeyCode::KeyD, turn < -0.08);
    robot.key(KeyCode::Space, turn.abs() > DRIFTS);
}

/// Somebody asks for a camp by the jetty, and it grows piece by piece.
fn assistant(robot: &mut Robot, folder: &Path) -> Done {
    robot.coin_rush(folder)?;
    let [x, y, z] = super::CAMPFIRE;
    let stone = |angle: f32, size: f32| {
        let (sin, cos) = angle.to_radians().sin_cos();
        json!({
            "prefab": "models/rock.glb", "name": "Fire stone",
            "position": [x + cos * 0.85, y - 0.12, z + sin * 0.85],
            "rotation": [0.0, angle * 2.0, 0.0], "scale": size,
        })
    };
    let steps = [
        (
            20,
            "objects_create",
            json!({ "objects": [stone(10.0, 0.42), stone(82.0, 0.36), stone(154.0, 0.44),
                                stone(226.0, 0.38), stone(298.0, 0.41)] }),
        ),
        (
            60,
            "objects_create",
            json!({ "objects": [{"effect": "fire", "name": "Campfire", "position": [x, y + 0.15, z], "scale": 1.7}] }),
        ),
        (
            105,
            "objects_create",
            json!({ "objects": [
                {"kind": "Bush", "position": [x + 1.9, y, z - 1.1], "scale": 0.9},
                {"kind": "Bush", "position": [x + 0.9, y, z + 2.0], "scale": 0.65},
                {"kind": "Bush", "position": [x - 2.2, y, z - 1.0], "scale": 0.8}] }),
        ),
        (150, "sky_set", json!({ "sky": "Golden hour" })),
        (
            185,
            "objects_create",
            json!({ "objects": [{"kind": "Point light", "name": "Firelight", "position": [x, y + 1.6, z]}] }),
        ),
    ];
    let camera = &mut robot.workspace().camera;
    camera.turn_to(0.35, -0.5);
    camera.look_at(Vec3::new(x - 0.4, 0.5, z), 3.3);
    robot.show_models(folder)?;
    robot.film_editor(&folder.join("camp"), 0..250, |robot, frame| {
        for (at, tool, arguments) in &steps {
            if *at == frame {
                let said = robot.tool(tool, arguments.clone())?;
                note(&said);
            }
        }
        Ok(())
    })?;
    robot.click_spot("menu Assistant")?;
    robot.save_picture(&folder.join("menu.png"))
}

const JUMPER: &str = "local Jumper = {
	height = 5, -- meters per second
	every_seconds = 1.5,
}

function Jumper:start()
	self:every(self.every_seconds, function()
		self.entity.velocity = vec(0, self.height, 0)
	end)
end

return Jumper
";

/// There and back in four seconds, so that the clip repeats without a jump.
const EASE: &str = "local Ease = {
	ease = \"smooth\",
}

function Ease:start()
	local left = self.entity.position
	local right = left + vec(9, 0, 0)
	local function move()
		local from, to = left, right
		left, right = right, left
		self:tween(1.4, function(part)
			self.entity.position = from:lerp(to, part)
		end, { ease = self.ease })
	end
	move()
	self:every(2, move)
end

return Ease
";

/// A game whose mistake is easy to see.
const WRONG: &str = "local Door = {}

function Door:update(dt)
	self.entity.position = self.entity.positon + vec(0, dt, 0)
end

return Door
";
const WRONG_CSHARP: &str = "public class Door : Script
{
    public override void Update(float dt)
    {
        Entity.Position.Y += dt;
    }
}
";

/// A plain floor and a wall behind it, so that nothing distracts from what
/// moves in front of them.
fn stage(robot: &mut Robot) -> Done {
    for (name, color) in [
        ("floor", "(0.10, 0.16, 0.24, 1.0)"),
        ("wall", "(0.05, 0.09, 0.15, 1.0)"),
    ] {
        let material = format!("materials/{name}.material.ron");
        let change = format!("(color: {color})");
        robot.tool(
            "material_set",
            json!({ "material": material, "change": change }),
        )?;
    }
    let part = |name: &str, material: &str, position: [f32; 3], scale: [f32; 3]| {
        let look = format!("(mesh: \"cube\", material: \"materials/{material}.material.ron\")");
        json!({ "kind": "Cube", "name": name, "position": position, "scale": scale,
                "components": { "MeshRenderer": look } })
    };
    let objects = [
        part("Stage floor", "floor", [0.0, -0.1, 0.0], [60.0, 0.2, 40.0]),
        part("Stage wall", "wall", [0.0, 10.0, -4.0], [60.0, 24.0, 0.2]),
    ];
    robot
        .tool("objects_create", json!({ "objects": objects }))
        .map(|_| ())
}

/// A text that stays at a place in the world: the place, and what hangs on it.
fn labels(robot: &mut Robot, texts: &[(&str, [f32; 3])]) -> Done {
    let places: Vec<Value> = texts
        .iter()
        .map(|(text, position)| {
            json!({ "kind": "Empty", "name": format!("At {text}"), "position": position })
        })
        .collect();
    robot.tool("objects_create", json!({ "objects": places }))?;
    let words: Vec<Value> = texts
        .iter()
        .map(|(text, _)| {
            json!({
                "kind": "Text", "name": format!("Label {text}"), "parent": format!("At {text}"),
                "components": {
                    "UiElement": "(follow: true, anchor: Center)",
                    "UiText": format!("(text: {text:?}, size: 28.0)"),
                },
            })
        })
        .collect();
    robot
        .tool("objects_create", json!({ "objects": words }))
        .map(|_| ())
}

const PLATE: &str = "local Button = {
	-- Which door it opens.
	door = object(),
	delay = 0.5, -- Seconds until it opens.
	-- What happens when somebody steps on it.
	pressed = event(),
}

function Button:open() end

return Button
";

/// Fields for an object and an event, and what the event calls.
fn fields(robot: &mut Robot, folder: &Path) -> Done {
    let ball = find_by_name(&robot.workspace().document, "Ball").ok_or("no ball")?;
    let door = find_by_name(&robot.workspace().document, "Box").ok_or("no box")?;
    robot.workspace().document.edit(ball, |node| {
        node.name = "Button".into();
        node.components.remove("Scripts");
    });
    let document = &mut robot.workspace().document;
    document.edit(door, |node| node.name = "Door".into());
    let script = robot
        .workspace()
        .new_script("button", Some(ball), ScriptLanguage::Lua);
    let script = script.ok_or("no script")?;
    robot.write(&script, PLATE)?;
    let values = format!(
        "[(file: {script:?}, values: {{\"door\": Object(\"Door\"), \"pressed\": Event([\
         (object: \"Door\", function: \"object.play\", value: Some(Text(\"open\"))),\
         (object: \"Sun\", function: \"object.visible\", value: Some(Bool(false)))])}})]"
    );
    robot.workspace().document.edit(ball, |node| {
        let text = RawValue::from_boxed_ron(values.into()).expect("it is written well");
        node.components.insert("Scripts".into(), text);
    });
    robot.workspace().select(ball, false);
    robot.wait(5);
    let field = robot.spot("field door")?;
    robot.point(field);
    robot.wait(60);
    robot.save_picture(&folder.join("fields.png"))
}

fn scripting(robot: &mut Robot, folder: &Path) -> Done {
    robot.make(folder, &Recipe::new("Boxes", Kind::ThreeD, Game::Empty))?;
    let ball = find_by_name(&robot.workspace().document, "Ball").ok_or("no ball")?;
    let script = robot
        .workspace()
        .new_script("jumper", Some(ball), ScriptLanguage::Lua);
    robot.write(&script.ok_or("no script")?, JUMPER)?;
    robot.workspace().select(ball, false);
    robot.wait(5);
    robot.save_picture(&folder.join("script.png"))?;
    fields(robot, folder)?;

    for (language, picture) in [
        (ScriptLanguage::CSharp, "new-csharp.png"),
        (ScriptLanguage::JavaScript, "new-javascript.png"),
    ] {
        robot.workspace().dialog = Some(Dialog::NewScript("door".into(), None, language));
        robot.wait(SETTLE);
        robot.save_picture(&folder.join(picture))?;
    }
    robot.workspace().dialog = None;

    let door = find_by_name(&robot.workspace().document, "Box").ok_or("no box")?;
    let script = robot
        .workspace()
        .new_script("door", Some(door), ScriptLanguage::Lua);
    robot.write(&script.ok_or("no script")?, WRONG)?;
    crate::console::clear();
    robot.workspace().start();
    robot.wait(30);
    robot.workspace().show = Some(Tab::Console);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("mistake.png"))?;
    robot.workspace().stop();
    robot.wait(2);

    // Every way to ease, one below the other.
    robot.empty_scene("easing")?;
    stage(robot)?;
    robot.write("scripts/ease.lua", EASE)?;
    let colors = ["red", "orange", "yellow", "green", "blue", "purple"];
    let ways = ["linear", "smooth", "in", "out", "back", "bounce"];
    let mut objects = Vec::new();
    let mut texts = Vec::new();
    for (row, (way, color)) in ways.iter().zip(colors).enumerate() {
        let y = 5.6 - row as f32 * 1.0;
        let paint = match color {
            "red" => "(0.75, 0.08, 0.06, 1.0)",
            "orange" => "(0.85, 0.27, 0.04, 1.0)",
            "yellow" => "(0.85, 0.6, 0.06, 1.0)",
            "green" => "(0.12, 0.5, 0.12, 1.0)",
            "blue" => "(0.05, 0.25, 0.75, 1.0)",
            _ => "(0.35, 0.12, 0.65, 1.0)",
        };
        let material = format!("materials/{color}.material.ron");
        robot.tool(
            "material_set",
            json!({ "material": material, "change": format!("(color: {paint})") }),
        )?;
        objects.push(json!({
            "kind": "Sphere", "name": way, "position": [-3.6, y, 0.0], "scale": 0.72,
            "components": {
                "MeshRenderer": format!("(mesh: \"sphere\", material: {material:?})"),
                "Scripts": format!("[(file: \"scripts/ease.lua\", values: {{\"ease\": Text({way:?})}})]"),
            },
        }));
        texts.push((*way, [-5.6, y, 0.0]));
    }
    robot.tool("objects_create", json!({ "objects": objects }))?;
    labels(robot, &texts)?;
    look_from(robot, [0.4, 3.1, 9.6], 0.0)?;
    robot.workspace().start();
    // One time there and back first, so that all of them are on their way.
    robot.wait(240);
    robot.film_game(&folder.join("easing"), 120, true, |_, _| {})?;
    robot.workspace().stop();
    robot.wait(2);

    // The same mistake in C#, which the compiler finds.
    robot.make(folder, &Recipe::new("Boxes C", Kind::ThreeD, Game::Empty))?;
    let door = find_by_name(&robot.workspace().document, "Box").ok_or("no box")?;
    let script = robot
        .workspace()
        .new_script("Door", Some(door), ScriptLanguage::CSharp);
    robot.write(&script.ok_or("no script")?, WRONG_CSHARP)?;
    crate::console::clear();
    robot.workspace().start();
    for _ in 0..80 {
        std::thread::sleep(std::time::Duration::from_millis(100));
        robot.wait(1);
    }
    robot.workspace().show = Some(Tab::Console);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("mistake-csharp.png"))?;
    robot.workspace().stop();
    robot.wait(2);
    Ok(())
}

/// Puts the game's camera somewhere, looking along -Z and down by `pitch`.
fn look_from(robot: &mut Robot, position: [f32; 3], pitch: f32) -> Done {
    robot
        .tool(
            "object_change",
            json!({ "object": "Camera", "position": position, "rotation": [pitch, 0.0, 0.0] }),
        )
        .map(|_| ())
}

/// Takes the script from the camera of Coin rush and puts it low over the
/// grass, so that every picture shows the same.
fn still(robot: &mut Robot) -> Done {
    robot.tool(
        "object_change",
        json!({
            "object": "Camera", "position": [0.7, 1.7, 7.0], "rotation": [-5.0, 9.0, 0.0],
            "components": { "Scripts": null },
        }),
    )?;
    // The coins turn, too.
    robot.tool("scene_save", json!({})).map(|_| ())
}

/// The window for new models, with a lamp that an assistant built.
fn new_model(robot: &mut Robot, folder: &Path) -> Done {
    let workspace = robot.workspace();
    workspace.open_new_model(None);
    workspace.new_model.way = crate::new_model::Way::Assistant;
    workspace.urage.form.about = "An old street lamp of cast iron with a lantern".into();
    workspace.urage.form.name = "street lamp".into();
    workspace.ask_assistant()?;
    crate::assistant::note("Built the model street lamp");
    robot.tool("model_build", super::new_model::lamp())?;
    robot.show_folder(real_runtime::AssetKind::Model, folder)?;
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("new-model.png"))?;
    let workspace = robot.workspace();
    workspace.dialog = None;
    workspace.new_model = Default::default();
    workspace.urage = Default::default();
    robot.wait(2);
    Ok(())
}

/// The window that cleans up a cannon made of ordinary shapes.
fn clean_up(robot: &mut Robot, folder: &Path) -> Done {
    let project = folder.join(format!("projects-{}/Cannon", std::process::id()));
    let recipe = Recipe::new("Cannon", Kind::ThreeD, Game::Empty);
    robot.editor.create(&project, &recipe);
    robot.wait(3);
    robot.with_cannon()?;
    let cannon = find_by_name(&robot.workspace().document, "Cannon").ok_or("no cannon")?;
    robot.workspace().select(cannon, false);
    robot.open_clean_up(crate::clean::Target::Objects(vec![cannon]))?;
    // It fades in first.
    robot.wait(40);
    robot.save_picture(&folder.join("clean-up.png"))?;
    robot.workspace().dialog = None;
    robot.wait(2);
    Ok(())
}

fn shaders(robot: &mut Robot, folder: &Path) -> Done {
    // High enough for the values below the other settings.
    robot.size = (WINDOW.0, 860);
    let project = folder.join(format!("projects-{}/Custom shaders", std::process::id()));
    copy_folder(Path::new("games/custom_shaders"), &project).map_err(|error| error.to_string())?;
    robot.editor.open(&project);
    robot.wait(3);
    robot.workspace().camera.turn_to(0.0, -0.1);
    robot
        .workspace()
        .camera
        .look_at(Vec3::new(0.2, 1.6, 0.0), 2.6);
    robot.workspace().material = Some("materials/liquid.material.ron".into());
    robot.show_folder(AssetKind::Shader, folder)?;
    robot.save_picture(&folder.join("shaders.png"))?;
    robot.size = WINDOW;
    Ok(())
}

/// A race with a camera that looks back, one above the whole track, and one beside the
/// road for a large screen.
fn cameras(robot: &mut Robot, folder: &Path) -> Done {
    let mut kart = Recipe::new("Cameras", Kind::ThreeD, Game::Kart);
    kart.platforms = vec![Platform::Desktop];
    robot.make(folder, &kart)?;
    let road = crate::templates::kart::middle_of_road().along(LOOKS_AHEAD);
    let track: Vec<[f32; 2]> = road.iter().map(|(at, _)| [at.x, at.z]).collect();
    let (low, high) = road
        .iter()
        .fold((Vec3::MAX, Vec3::MIN), |(low, high), (at, _)| {
            (low.min(*at), high.max(*at))
        });
    let middle = (low + high) * 0.5;
    // Turned a quarter, the longer side goes across.
    let size = high - low;
    let tall = (size.x + 24.0).max((size.z + 24.0) / MAP_SHAPE);
    robot.tool(
        "material_set",
        json!({ "material": "materials/marker.material.ron",
                "change": "(color: (1.0, 0.12, 0.05, 1.0), unlit: true, on_top: true)" }),
    )?;
    let forward = |ahead: real_engine::prelude::Vec2| Vec3::new(ahead.x, 0.0, ahead.y);
    let (beside, along) = (road[SCREEN_AT].0, forward(road[SCREEN_AT].1));
    let side = along.cross(Vec3::Y).normalize();
    let screen = beside - side * 9.0;
    let facing = (-along.x).atan2(-along.z).to_degrees() + 22.0;
    let post = |name: &str, x: f32| {
        json!({ "kind": "Cube", "name": name, "parent": "Big screen",
                "position": [x, -2.6, -0.12], "scale": [0.25, 5.0, 0.2],
                "components": { "MeshRenderer": "(mesh: \"cube\", material: \"materials/dark.material.ron\")" } })
    };
    let panel = |name: &str, image: &str, anchor: &str, at: [f32; 2], size: [f32; 2]| {
        json!({ "kind": "Image", "name": name, "components": {
            "UiElement": format!("(anchor: {anchor}, position: ({}, {}), size: ({}, {}))", at[0], at[1], size[0], size[1]),
            "UiPanel": format!("(image: Some(\"camera:{image}\"), corner: 14.0, border: 3.0, border_color: (1.0, 1.0, 1.0, 0.8))"),
        } })
    };
    let objects = json!([
        { "kind": "Camera for a screen", "name": "Looks back", "parent": "Player",
          "position": [0.0, 1.5, 1.6], "rotation": [-6.0, 180.0, 0.0],
          "components": { "CameraPicture": "(name: \"Back\", size: (960, 300))" } },
        { "kind": "Camera for a screen", "name": "Looks down",
          "position": [middle.x, 45.0, middle.z], "rotation": [-90.0, 90.0, 0.0],
          "components": {
            "CameraPicture": format!("(name: \"Map\", size: (512, 320), times_per_second: 15.0, projection: Orthographic(height: {tall}))"),
            "Layers": "(numbers: [1, 2])" } },
        { "kind": "Sphere", "name": "Marker", "parent": "Player", "position": [0.0, 12.0, 0.0], "scale": 9.0,
          "components": { "MeshRenderer": "(mesh: \"sphere\", material: \"materials/marker.material.ron\")",
                          "Layers": "(numbers: [2])" } },
        { "kind": "Camera for a screen", "name": "Beside the road", "position": [0.0, 0.0, 0.0],
          "components": { "CameraPicture": "(name: \"Road\", size: (640, 360))" } },
        { "kind": "Screen", "name": "Big screen", "position": [screen.x, screen.y + 5.6, screen.z],
          "rotation": [0.0, facing, 0.0],
          "components": { "Sprite": "(image: Some(\"camera:Road\"), size: (8.0, 4.5), unlit: true)" } },
        panel("Mirror", "Back", "Top", [0.0, 20.0], [480.0, 150.0]),
        panel("Map", "Map", "Right", [-20.0, -20.0], [320.0, 200.0]),
    ]);
    robot.tool("objects_create", json!({ "objects": objects }))?;
    let frame = json!({ "kind": "Cube", "name": "Frame", "parent": "Big screen",
        "position": [0.0, 0.0, -0.13], "scale": [8.5, 5.0, 0.2],
        "components": { "MeshRenderer": "(mesh: \"cube\", material: \"materials/dark.material.ron\")" } });
    let parts = json!([frame, post("Left post", -3.0), post("Right post", 3.0)]);
    robot.tool("objects_create", json!({ "objects": parts }))?;
    // Between the start and the screen, and looks at who comes.
    let (at, ahead) = (road[SCREEN_AT + 2].0, forward(road[SCREEN_AT + 2].1));
    let eye = at + ahead.cross(Vec3::Y).normalize() * 6.0 + Vec3::Y * 2.2;
    let look = road[SCREEN_AT - 3].0 - eye;
    let turn = (-look.x).atan2(-look.z).to_degrees();
    robot.tool(
        "object_change",
        json!({ "object": "Beside the road", "position": eye.to_array(), "rotation": [-4.0, turn, 0.0] }),
    )?;
    let view = &mut robot.workspace().camera;
    view.turn_to(facing.to_radians() + 0.35, -0.22);
    view.look_at(screen + Vec3::Y * 3.0, 12.0);
    let chosen = find_by_name(&robot.workspace().document, "Looks down");
    if let Some(chosen) = chosen {
        robot.workspace().select(chosen, false);
    }
    robot.wait(PLAY_FRAMES);
    // Its layers are the last of its settings.
    robot.scroll(egui::pos2(WINDOW.0 as f32 - 150.0, 400.0), 400.0);
    robot.wait(10);
    robot.save_picture(&folder.join("cameras.png"))?;
    robot.workspace().start();
    robot.wait(PLAY_FRAMES);
    let mut corner = 3;
    robot.film_game(&folder.join("race"), 300, true, |robot, frame| {
        let press = match frame {
            5 => "Sports",
            30 => "Drive",
            _ => "",
        };
        if !press.is_empty() {
            if let Err(problem) = robot.tap(press, CLIP) {
                log::error!("{problem}");
            }
        }
        if frame > 35 {
            drive(robot, &track, &mut corner)
        }
    })?;
    robot.workspace().stop();
    Ok(())
}

/// Which place of the road has the large screen beside it.
const SCREEN_AT: usize = 9;
/// Of the map in the corner: how much wider than high it is.
const MAP_SHAPE: f32 = 1.6;

fn walking(robot: &mut Robot, folder: &Path) -> Done {
    robot.make(folder, &Recipe::new("Walking", Kind::ThreeD, Game::Empty))?;
    super::walking::course(robot);
    robot.workspace().walking.shown = true;
    super::walking::look(robot);
    robot.wait(90);
    robot.save_picture(&folder.join("walkable.png"))
}

/// Stairs in the tab Nodes: a graph that is small enough to read.
fn geometry_nodes(robot: &mut Robot, folder: &Path) -> Done {
    const STAIRS: &str = r##"# Stairs

## Variables
- steps: number = 9, shown: "How many steps there are"
- color: text = "#a5683a", shown

## Steps
- places = row(count: steps, step: [0, 0.18, -0.3])
- step = bevel(shape: box(size: [1.4, 0.14, 0.36]), width: 0.03)
- stairs = place copies(points: places, shape_1: step)
- result(shape: paint(shape: stairs, color: color))
"##;
    let recipe = Recipe::new("Stairs", Kind::ThreeD, Game::Empty);
    robot.make(folder, &recipe)?;
    robot.tool("geometry_from_markdown", json!({ "markdown": STAIRS }))?;
    robot.workspace().open_nodes("models/stairs.geometry.ron");
    let room = crate::alone::Room::Window;
    robot.workspace().give_room(room, Some(Tab::Nodes));
    robot.wait(SETTLE);
    let fit = robot.workspace().spot("graph").ok_or("no graph")?;
    robot.point(fit.left_bottom() + egui::vec2(260.0, -30.0));
    robot.press(egui::Key::F, egui::Modifiers::NONE);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("stairs.png"))?;
    robot.workspace().give_room(crate::alone::Room::Panel, None);
    robot.wait(2);
    grown_models(robot, folder)
}

/// Where the geometry nodes of the library are described, from the folder of the repository.
/// Never the whole path: a program that is given away would contain it.
const GROWN: &str = "games/tools/library/geometry";

/// All models of geometry nodes in the library beside each other, and the fence with
/// the points of its line and its values.
fn grown_models(robot: &mut Robot, folder: &Path) -> Done {
    robot.empty_scene("grown")?;
    stage(robot)?;
    let rough = "(surface: Lit, color: (1.0, 1.0, 1.0, 1.0), params: (0.0, 0.85, 0.0, 0.0))";
    robot.write("materials/rough.material.ron", rough)?;
    let places = [
        ("round-tower", "Tower", [-5.2, 0.0, -2.0], 180.0, ""),
        (
            "rope-bridge",
            "Bridge",
            [0.2, 0.55, -2.2],
            90.0,
            "\"length\": Number(6.0), \"sag\": Number(0.4)",
        ),
        ("stairs", "Stairs", [5.2, 0.0, 0.0], 0.0, ""),
        ("pipe", "Pipe", [-3.6, 0.0, 1.6], 0.0, ""),
        ("wooden-fence", "Wooden fence", [1.4, 0.0, 3.2], 0.0, ""),
        (
            "stone-wall",
            "Wall",
            [1.6, 0.0, 0.5],
            0.0,
            "\"height\": Number(0.8)",
        ),
    ];
    let mut objects = Vec::new();
    for (name, title, at, turn, settings) in places {
        let graph = std::fs::read_to_string(format!("{GROWN}/{name}.geometry.ron"));
        let file = format!("models/{name}.geometry.ron");
        robot.write(&file, &graph.map_err(|error| error.to_string())?)?;
        let nodes = format!(
            "(file: {file:?}, material: \"materials/rough.material.ron\", settings: {{{settings}}})"
        );
        objects.push(json!({
            "name": title, "position": at, "rotation": [0.0, turn, 0.0],
            "components": { "GeometryNodes": nodes }
        }));
    }
    robot.tool("objects_create", json!({ "objects": objects }))?;
    robot.workspace().selection.clear();
    let look = json!({ "target": [0.2, 1.3, -0.6], "distance": 10.5, "yaw": 0.0, "pitch": -13.0 });
    robot.tool("view_look", look)?;
    robot
        .workspace()
        .give_room(crate::alone::Room::Window, Some(Tab::Scene));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("grown.png"))?;
    robot.workspace().give_room(crate::alone::Room::Panel, None);

    let fence = find_by_name(&robot.workspace().document, "Wooden fence").ok_or("no fence")?;
    robot.workspace().select(fence, false);
    let look = json!({ "object": fence, "distance": 6.0, "yaw": 20.0, "pitch": -24.0 });
    robot.tool("view_look", look)?;
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("fields.png"))
}

fn models(robot: &mut Robot, folder: &Path) -> Done {
    robot.coin_rush(folder)?;
    // One of several that are made from the same model.
    let rock = find_by_name(&robot.workspace().document, "Rock").ok_or("no rock")?;
    robot.workspace().select(rock, false);
    robot.tool(
        "view_look",
        json!({ "object": rock, "distance": 7.0, "yaw": 250.0, "pitch": -14.0 }),
    )?;
    robot.show_models(folder)?;
    robot.save_picture(&folder.join("models.png"))?;

    let row = robot.spot("row Rock")?;
    robot.right_click(row);
    let with = robot.spot("Replace all like this")?;
    robot.point(with);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("replace.png"))?;
    robot.point(Pos2::ZERO);
    robot.click(Pos2::new(600.0, 14.0));

    new_model(robot, folder)?;
    clean_up(robot, folder)?;
    robot.coin_rush(folder)?;

    // The same place on every quality.
    still(robot)?;
    robot.workspace().start();
    robot.wait(30);
    for level in QualityLevel::ALL {
        robot.workspace().set_quality(Quality {
            level,
            auto_tune: false,
            ..Quality::default()
        });
        robot.wait(60);
        let name = format!("quality-{}.png", level.name());
        robot.save_game(&folder.join(name), CLIP, false)?;
    }
    robot.workspace().stop();
    robot.workspace().set_quality(Quality::default());
    robot.wait(2);
    Ok(())
}

/// Pictures of a turning coin, and pixels in each.
const COIN_TURNS: u32 = 8;
/// Things and figures from numbers, on the stage and in the editor.
fn objects(robot: &mut Robot, folder: &Path) -> Done {
    robot.make(folder, &Recipe::new("Things", Kind::ThreeD, Game::Empty))?;
    let turned = |kind: &str, at: [f32; 3], turn: f32, components: Value| {
        json!({ "kind": kind, "name": kind, "position": at, "rotation": [0.0, 180.0 + turn, 0.0],
                "components": components })
    };
    let prop = |kind: &str, text: &str| json!({ "Prop": format!("(kind: {kind}, {text})") });
    let usual = || json!({});
    robot.empty_scene("things")?;
    stage(robot)?;
    let objects = [
        turned(
            "Door",
            [-3.9, 0.0, -1.6],
            14.0,
            prop("Door", "open: 0.45, moss: 0.4"),
        ),
        turned("Ruin", [-1.9, 0.0, -2.0], 0.0, usual()),
        turned("Window", [0.2, 0.55, -3.6], 0.0, usual()),
        turned("Torch", [2.05, 1.3, -3.7], 0.0, usual()),
        turned("Fire bowl", [3.1, 0.0, -1.7], 20.0, usual()),
        turned("Grass block", [5.3, 0.0, -1.6], 24.0, usual()),
        turned("Barrel", [-2.6, 0.0, 0.1], 10.0, usual()),
        turned("Crate", [-1.35, 0.0, 0.0], 24.0, usual()),
        turned("Chest", [0.15, 0.0, 0.7], -18.0, prop("Chest", "open: 1.0")),
        turned("Metal drum", [1.5, 0.0, 0.0], 30.0, usual()),
        turned("Ice block", [2.8, 0.0, 0.5], -24.0, usual()),
        turned("Rock", [4.1, 0.0, 0.9], 0.0, usual()),
        turned("Spikes", [-3.9, 0.0, 1.1], 14.0, usual()),
        turned("Coin", [-0.75, 0.42, 1.5], 24.0, usual()),
        turned("Domino", [-1.9, 0.0, 1.5], -24.0, usual()),
    ];
    robot.tool("objects_create", json!({ "objects": objects }))?;
    look_from(robot, [0.35, 2.3, 6.4], -11.0)?;
    robot.workspace().start();
    robot.wait(30);
    robot.save_game(&folder.join("things.png"), CLIP, false)?;
    robot.workspace().stop();
    robot.wait(2);

    let chest = find_by_name(&robot.workspace().document, "Chest").ok_or("no chest")?;
    robot.workspace().select(chest, false);
    robot.tool(
        "view_look",
        json!({ "object": chest, "distance": 4.4, "yaw": 0.0, "pitch": -18.0 }),
    )?;
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("things-editor.png"))?;

    robot.empty_scene("toppings")?;
    stage(robot)?;
    let block = |at: [f32; 3], text: &str| {
        turned(
            "Grass block",
            at,
            0.0,
            json!({ "Prop": format!("(kind: Block, {text})") }),
        )
    };
    let size = "size: (2.0, 1.1, 2.0)";
    let mut objects = Vec::new();
    for (index, top) in ["Snow", "Sand", "Earth", "Moss", "Leaves"]
        .into_iter()
        .enumerate()
    {
        let x = index as f32 * 2.6 - 5.2;
        objects.push(block([x, 0.0, -5.0], &format!("{size}, top: {top}")));
    }
    for (index, top) in ["Slabs", "Planks", "Ice", "Lava", "Bare"]
        .into_iter()
        .enumerate()
    {
        let x = index as f32 * 2.6 - 5.2;
        objects.push(block([x, 0.0, -2.4], &format!("{size}, top: {top}")));
    }
    for (index, made) in [
        "body: Stone, top: Moss, litter: Mushrooms",
        "body: Earth, litter: Flowers",
        "body: Wood, top: Grass",
        "body: Ice, top: Snow, litter: Icicles",
    ]
    .into_iter()
    .enumerate()
    {
        let x = index as f32 * 2.6 - 3.9;
        objects.push(block([x, 0.0, 0.3], &format!("{size}, {made}")));
    }
    // One platform out of three, whose left is on the right here.
    for (index, joins) in [
        "join_left: true",
        "join_left: true, join_right: true",
        "join_right: true",
    ]
    .into_iter()
    .enumerate()
    {
        let x = index as f32 * 2.4 - 2.4;
        let text = format!("size: (2.4, 0.9, 1.7), {joins}, seed: {}", index as u32 + 2);
        objects.push(block([x, 0.0, 3.0], &text));
    }
    robot.tool("objects_create", json!({ "objects": objects }))?;
    look_from(robot, [0.0, 6.6, 7.6], -38.0)?;
    robot.workspace().start();
    robot.wait(30);
    robot.save_game(&folder.join("toppings.png"), CLIP, false)?;
    robot.workspace().stop();
    robot.wait(2);

    robot.empty_scene("figures")?;
    stage(robot)?;
    let moving = |kind: &str, x: f32, turn: f32, clip: &str| {
        let model = if kind == "Crab" { "Crab" } else { "Person" };
        let player = format!("(clip: {clip:?}, model: {model:?}, looping: true)");
        turned(
            kind,
            [x, 0.0, 0.0],
            turn,
            json!({ "AnimationPlayer": player }),
        )
    };
    let objects = [
        moving("Explorer", -5.6, -24.0, "Run"),
        moving("Hiker", -4.2, -20.0, "Walk"),
        moving("Farmer", -2.6, -12.0, "Idle"),
        moving("Wizard", -1.0, -4.0, "Cheer"),
        moving("Child", 0.5, 4.0, "Wave"),
        moving("Strong person", 2.0, 10.0, "Idle"),
        moving("Crab", 3.8, 16.0, "Snap"),
        turned("Spiky ball", [5.3, 0.0, -0.4], 24.0, usual()),
    ];
    robot.tool("objects_create", json!({ "objects": objects }))?;
    look_from(robot, [-0.15, 1.55, 6.0], -6.0)?;
    robot.workspace().start();
    robot.wait(48);
    robot.save_game(&folder.join("figures.png"), CLIP, false)?;
    robot.workspace().stop();
    robot.wait(2);
    Ok(())
}

const COIN: u32 = 96;

/// A sprite sheet: a gold coin that turns once.
fn coin_sheet() -> image::RgbaImage {
    image::RgbaImage::from_fn(COIN * COIN_TURNS, COIN, |x, y| {
        let turn = (x / COIN) as f32 / COIN_TURNS as f32 * std::f32::consts::PI;
        let wide = turn.cos().abs().max(0.12);
        let half = COIN as f32 * 0.5;
        let across = ((x % COIN) as f32 + 0.5 - half) / (half - 6.0);
        let down = (y as f32 + 0.5 - half) / (half - 6.0);
        let from_middle = (across / wide).hypot(down);
        let light = 1.0 - 0.25 * (across / wide + down).clamp(-1.0, 1.0);
        let color = match from_middle {
            r if r > 1.0 => return image::Rgba([0; 4]),
            r if r > 0.86 => [168.0, 98.0, 14.0],
            r if r > 0.68 => [255.0 * light.min(1.0), 196.0 * light, 46.0 * light],
            r if r > 0.6 => [196.0, 122.0, 20.0],
            // A gem in the middle.
            _ if across.abs() / wide + down.abs() < 0.36 => [255.0, 240.0, 170.0],
            _ => [240.0 * light.min(1.0), 168.0 * light, 34.0 * light],
        };
        let [r, g, b] = color.map(|value: f32| value.clamp(0.0, 255.0) as u8);
        image::Rgba([r, g, b, 255])
    })
}

fn animation(robot: &mut Robot, folder: &Path) -> Done {
    let mut recipe = Recipe::new("Movements", Kind::ThreeD, Game::Platformer);
    recipe.camera = Some(Camera::ThirdPerson);
    recipe.angle = Some(Angle::Free);
    robot.make(folder, &recipe)?;

    // The rules that the preset's figure moves by, in a window high enough to
    // see all of them.
    robot.size = (1200, 1700);
    let figure = find_by_name(&robot.workspace().document, "Figure").ok_or("no figure")?;
    robot.workspace().select(figure, false);
    robot.wait(SETTLE);
    for place in [Pos2::new(949.0, 600.0), Pos2::new(949.0, 571.0)] {
        robot.click(place);
        robot.wait(SETTLE);
    }
    robot.save_picture(&folder.join("states.png"))?;
    robot.size = WINDOW;
    robot.wait(5);

    // They in action.
    robot.workspace().start();
    robot.wait(PLAY_FRAMES);
    robot.film_game(&folder.join("rules"), 150, false, |robot, frame| {
        robot.key(KeyCode::KeyW, (25..110).contains(&frame));
        robot.key(KeyCode::Space, (62..70).contains(&frame));
    })?;
    robot.workspace().stop();
    robot.wait(2);

    // Every movement of the figure, side by side.
    robot.empty_scene("movements")?;
    let clips = ["Idle", "Walk", "Run", "Jump", "Cheer", "Sit"];
    stage(robot)?;
    let mut objects = Vec::new();
    let mut texts = Vec::new();
    for (number, clip) in clips.iter().enumerate() {
        let x = (number as f32 - 2.5) * 1.75;
        objects.push(json!({
            "kind": "Person", "name": clip, "position": [x, 0.0, 0.0],
            "rotation": [0.0, 215.0, 0.0],
            "components": { "AnimationPlayer": format!("(clip: {clip:?}, model: \"Person\", looping: true)") },
        }));
        texts.push((*clip, [x, 2.6, 0.0]));
    }
    robot.tool("objects_create", json!({ "objects": objects }))?;
    labels(robot, &texts)?;
    look_from(robot, [0.0, 1.75, 7.6], -4.0)?;
    robot.workspace().start();
    robot.wait(60);
    robot.film_game(&folder.join("movements"), 180, true, |_, _| {})?;
    robot.workspace().stop();
    robot.wait(2);

    // A sprite sheet, and what it becomes.
    robot.make(folder, &Recipe::new("Coin", Kind::TwoD, Game::Empty))?;
    let sheet = coin_sheet();
    sheet
        .save(folder.join("sheet.png"))
        .map_err(|error| error.to_string())?;
    let mut bytes = std::io::Cursor::new(Vec::new());
    sheet
        .write_to(&mut bytes, image::ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    let images = folder.join(format!("projects-{}/Coin/images", std::process::id()));
    std::fs::create_dir_all(&images).map_err(|error| error.to_string())?;
    std::fs::write(images.join("coin.png"), bytes.into_inner())
        .map_err(|error| error.to_string())?;
    robot.workspace().refresh();
    robot.empty_scene("coin")?;
    robot.tool(
        "objects_create",
        json!({ "objects": [{ "kind": "Sprite", "name": "Coin", "components": {
            "Sprite": "(image: Some(\"images/coin.png\"), size: (3.0, 3.0))",
            "SpriteAnimation": "(columns: 8, rows: 1, clips: [(name: \"turn\", first: 0, count: 8, pictures_per_second: 12.0, looping: true)])",
        }}]}),
    )?;
    // Their signs would stand on the coin.
    for (sign, x) in [("Camera", 4.4), ("Sun", -4.4)] {
        robot.tool(
            "object_change",
            json!({ "object": sign, "position": [x, 1.6, 0.0] }),
        )?;
    }
    let coin = find_by_name(&robot.workspace().document, "Coin").ok_or("no coin")?;
    robot.workspace().select(coin, false);
    robot.wait(5);
    robot.film_editor(&folder.join("sprite"), 0..80, |_, _| Ok(()))
}

/// Objects that become sprites, a part of the guide about 2D: the menu, the
/// window, a figure to all sides and the palettes.
fn sprites(robot: &mut Robot, folder: &Path) -> Done {
    robot.make(folder, &Recipe::new("Sprites", Kind::ThreeD, Game::Empty))?;
    let hero = crate::kinds::figure_file();
    robot.workspace().project.write("models/hero.glb", hero)?;
    robot.workspace().refresh();
    let old = robot.workspace().document.ids().to_vec();
    robot.workspace().document.remove(&old);
    robot.tool(
        "objects_create",
        json!({ "objects": [
            { "kind": "Sun", "name": "Sun", "rotation": [-48, 28, 0], "position": [0, 40, 0] },
            { "kind": "Plane", "name": "Floor", "scale": [60, 1, 60] },
            { "kind": "Pickup", "name": "Pickup", "position": [-1.6, 0, 0], "rotation": [0, -62, 0] },
            { "kind": "Tree", "name": "Tree", "position": [3.4, 0, -2.5] },
            { "name": "Hero", "prefab": "models/hero.glb", "position": [2, 1, 1.2], "rotation": [0, 180, 0] },
        ]}),
    )?;
    robot.workspace().save();
    robot.workspace().camera.turn_to(0.12, -0.16);
    robot
        .workspace()
        .camera
        .look_at(Vec3::new(0.4, 1.4, 0.0), 2.9);
    robot.wait(SETTLE);
    let row = robot.spot("row Pickup")?;
    robot.click(row);
    robot.right_click(row);
    let entry = robot.spot("turn into 2D")?;
    robot.point(entry);
    robot.wait(20);
    robot.save_picture(&folder.join("menu.png"))?;
    robot.click(entry);
    robot.finish_sprite()?;
    robot.wait(4);
    robot.save_picture(&folder.join("recipe.png"))?;
    robot.workspace().close_sprite();
    robot.workspace().dialog = None;

    // The figure runs to all sides.
    robot.tool(
        "sprite_set",
        json!({ "sprite": "runner", "model": "models/hero.glb", "change":
            "(turn: 180.0, tilt: 40.0, directions: Eight, pixels_per_meter: 128, show: Animations([(animation: \"Run\", name: \"run\", pictures: 6)]))" }),
    )?;
    let read = |robot: &mut Robot, name: &str| {
        let path = robot.workspace().project.path(name);
        std::fs::read_to_string(path).map_err(|error| error.to_string())
    };
    robot.lay_flat("sprites/runner.prefab.ron")?;
    let runner = read(robot, "sprites/runner.prefab.ron")?;
    let ground = json!({ "kind": "Sprite", "name": "Ground", "position": [0, 0, -9], "components": {
        "Sprite": "(size: (60, 40), color: (0.10, 0.17, 0.13, 1.0), unlit: true)" }});
    let mut objects = vec![ground.clone()];
    let ways = [
        "right",
        "up right",
        "up",
        "up left",
        "left",
        "down left",
        "down",
        "down right",
    ];
    for (index, way) in ways.into_iter().enumerate() {
        let (up, across) = (index as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
        for (look, x) in [("", -4.1), ("_pixel", 4.1)] {
            let text = runner
                .replace("clip:\"\"", &format!("clip:\"run {way}\""))
                .replace("runner.png", &format!("runner{look}.png"));
            let file = format!("prefabs/{way}{look}.prefab.ron");
            robot.workspace().project.write(&file, text)?;
            objects.push(json!({ "name": way, "prefab": file,
                "position": [x + across * 2.45, up * 1.95, -up] }));
        }
    }
    robot.workspace().refresh();
    robot.flat_scene("sides", &objects, 0.35, 1.95)?;
    robot.save_scene(folder, "sides")?;

    // The same truck in several palettes.
    let mut objects = vec![ground];
    for (index, change) in [
        "(looks: Smooth)",
        "(looks: PixelArt)",
        "(looks: PixelArt, pixel_art: (palette: Ready(\"PICO-8\")))",
        "(looks: PixelArt, pixel_art: (palette: Ready(\"Commodore 64\"), dither: Pattern))",
        "(looks: PixelArt, pixel_art: (palette: Ready(\"Night\"), dither: Pattern))",
        "(looks: PixelArt, pixel_art: (palette: Ready(\"Game Boy\"), dither: Pattern))",
    ]
    .into_iter()
    .enumerate()
    {
        let name = format!("truck {index}");
        robot.tool(
            "sprite_set",
            json!({ "sprite": name, "model": "sprites/Pickup 3D.prefab.ron", "change": change }),
        )?;
        robot.tool(
            "sprite_set",
            json!({ "sprite": name, "change": "(turn: -62.0, tilt: 12.0)" }),
        )?;
        robot.lay_flat(&format!("sprites/{name}.prefab.ron"))?;
        let (across, down) = ((index % 3) as f32, (index / 3) as f32);
        objects.push(
            json!({ "name": name, "prefab": format!("sprites/{name}.prefab.ron"),
            "position": [(across - 1.0) * 5.4, 1.8 - down * 3.6, 0] }),
        );
    }
    robot.flat_scene("palettes", &objects, 0.35, 2.05)?;
    robot.save_scene(folder, "palettes")
}

/// Pictures of a van from all around, and the van beside its sprite while the camera
/// goes around both, a part of the guide about 2D.
fn fake_3d(robot: &mut Robot, folder: &Path) -> Done {
    const FRAMES: u32 = 240;
    super::fake_3d::scene(robot, folder)?;
    let van = find_by_name(&robot.workspace().document, "Van").ok_or("no van")?;
    robot.workspace().open_sprite_of(van);
    robot.finish_sprite()?;
    robot.click_spot("choice Fake 3D")?;
    robot.finish_sprite()?;
    robot.wait(4);
    robot.save_picture(&folder.join("window.png"))?;
    robot.workspace().close_sprite();
    robot.workspace().dialog = None;
    super::fake_3d::sprites(robot)?;
    robot.workspace().selection.clear();
    robot.workspace().grid = false;
    robot.workspace().tool = crate::gizmo::Tool::Select;
    let mut film = None;
    for frame in 0..FRAMES {
        let part = frame as f32 / FRAMES as f32 * std::f32::consts::TAU;
        let camera = &mut robot.workspace().camera;
        camera.turn_to(part, -0.4 + 0.22 * (part * 2.0).sin());
        camera.look_at(Vec3::new(0.0, 0.9, 0.0), 3.0);
        robot.wait(if frame == 0 { SETTLE } else { 1 });
        let picture = robot.scene_picture()?;
        let size = (picture.width, picture.height);
        let film = match &mut film {
            Some(film) => film,
            None => film.insert(Film::new(&folder.join("turn.mkv"), size)?),
        };
        film.add(picture)?;
    }
    film.map_or(Ok(()), Film::finish)
}

impl Robot {
    /// Shows a sprite as in a 2D project. In a 3D one it stands in the light of the scene, and
    /// these pictures have none.
    fn lay_flat(&mut self, prefab: &str) -> Done {
        let project = &self.workspace().project;
        let text = std::fs::read_to_string(project.path(prefab));
        let text = text.map_err(|error| error.to_string())?;
        let mut scene = Scene::from_ron(&text).map_err(|error| error.to_string())?;
        for entity in &mut scene.entities {
            entity.components.remove("Standing");
        }
        let text = scene.to_ron().map_err(|error| error.to_string())?;
        self.workspace().project.write(prefab, text)
    }

    /// A scene with only these objects, unlit, seen from the front.
    fn flat_scene(&mut self, name: &str, objects: &[Value], y: f32, radius: f32) -> Done {
        self.workspace().save();
        self.tool("scene_new", json!({ "name": name, "unsaved": "discard" }))?;
        let old = self.workspace().document.ids().to_vec();
        self.workspace().document.remove(&old);
        self.tool("objects_create", json!({ "objects": objects }))?;
        let workspace = self.workspace();
        workspace.camera.two_d = true;
        workspace.camera.look_at(Vec3::new(0.0, y, 0.0), radius);
        workspace.selection.clear();
        workspace.grid = false;
        self.wait(SETTLE);
        Ok(())
    }

    /// Only the scene view, without the editor around it.
    pub(super) fn save_scene(&mut self, folder: &Path, name: &str) -> Done {
        let picture = self.scene_picture()?;
        std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
        let (width, height) = (picture.width, picture.height);
        let file = folder.join(format!("{name}.png"));
        image::save_buffer(file, &picture.rgba, width, height, image::ColorType::Rgba8)
            .map_err(|error| error.to_string())
    }

    /// The same as a picture in memory.
    fn scene_picture(&mut self) -> Result<Image, String> {
        let whole = self.picture()?;
        let view = self.workspace().view_rect.shrink(1.0);
        let whole = image::RgbaImage::from_raw(whole.width, whole.height, whole.rgba);
        let whole = whole.ok_or("the picture is not complete")?;
        // Below the tools at its top.
        let [left, top, wide, high] = [
            view.left(),
            view.top() + 48.0,
            view.width(),
            view.height() - 48.0,
        ]
        .map(|part| (part * SHARP) as u32);
        let part = image::imageops::crop_imm(&whole, left, top, wide, high).to_image();
        Ok(Image {
            width: part.width(),
            height: part.height(),
            rgba: part.into_raw(),
            nearest: false,
        })
    }
}

/// A floor of stones from above, `size` in pixels: its colors and where each
/// spot of it faces.
fn stone_floor(size: [u32; 2]) -> [image::DynamicImage; 2] {
    let random = |x: i32, y: i32| {
        let mixed = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
        let mixed = (mixed ^ (mixed >> 13)).wrapping_mul(1_274_126_177);
        ((mixed ^ (mixed >> 16)) % 1024) as f32 / 1023.0
    };
    let noise = |x: f32, y: f32| {
        let (left, top) = (x.floor(), y.floor());
        let ease = |t: f32| t * t * (3.0 - 2.0 * t);
        let (across, down) = (ease(x - left), ease(y - top));
        let at = |dx: i32, dy: i32| random(left as i32 + dx, top as i32 + dy);
        let above = at(0, 0) + (at(1, 0) - at(0, 0)) * across;
        let below = at(0, 1) + (at(1, 1) - at(0, 1)) * across;
        above + (below - above) * down
    };
    // The height of a spot, and which stone it is on.
    let stone = |x: f32, y: f32| {
        let (x, y) = (
            x + noise(x / 23.0, y / 23.0) * 7.0,
            y + noise(x / 19.0 + 40.0, y / 19.0) * 7.0,
        );
        let row = (y / 68.0).floor();
        let wide = 84.0 + 50.0 * random(row as i32, 77);
        let along = x / wide + random(row as i32, 5);
        let edge = |part: f32, length: f32| (0.5 - (part.fract() - 0.5).abs()) * length;
        let (a, b) = (edge(along, wide), edge(y / 68.0, 68.0));
        // Round corners and a soft rim.
        let corner = ((14.0 - a).max(0.0).powi(2) + (14.0 - b).max(0.0).powi(2)).sqrt();
        let rim = ((14.0 - corner) / 11.0).clamp(0.0, 1.0);
        let rough = noise(x / 11.0, y / 11.0) * 1.3 + noise(x / 4.0, y / 4.0) * 0.4;
        let height = (1.0 - (1.0 - rim).powi(2)) * 5.0 + rough;
        (
            height,
            rim,
            random(along.floor() as i32 * 7 + 3, row as i32),
        )
    };
    let mut colors = image::RgbImage::new(size[0], size[1]);
    let mut normals = image::RgbImage::new(size[0], size[1]);
    for (x, y, color) in colors.enumerate_pixels_mut() {
        let (x_at, y_at) = (x as f32 + 1000.0, y as f32 + 1000.0);
        let (height, rim, which) = stone(x_at, y_at);
        let shade = (0.62 + 0.38 * rim) * (0.86 + 0.20 * which) * (0.94 + 0.03 * (height - 5.0));
        let moss = (noise(x_at / 60.0, y_at / 60.0) - 0.45).max(0.0) * (1.3 - rim) * 1.6;
        let mixed = |stone: f32, moss_color: f32| {
            ((stone + (moss_color - stone) * moss.min(0.8)) * shade).clamp(0.0, 255.0) as u8
        };
        color.0 = [mixed(158.0, 84.0), mixed(150.0, 122.0), mixed(146.0, 62.0)];
        let across = height - stone(x_at + 1.0, y_at).0;
        let up = stone(x_at, y_at + 1.0).0 - height;
        let long = (across * across + up * up + 1.0).sqrt();
        normals.get_pixel_mut(x, y).0 =
            [across, up, 1.0].map(|part| ((part / long * 0.5 + 0.5) * 255.0) as u8);
    }
    [colors.into(), normals.into()]
}

/// A lamp goes all the way around a crate, seen from above. The shadows and
/// the lit sides turn with it.
fn lamp_circle(robot: &mut Robot, folder: &Path, images: &Path) -> Done {
    let [colors, normals] = stone_floor([1280, 720]);
    // The lamp: a bright middle and a glow around it.
    let glow = image::RgbaImage::from_fn(128, 128, |x, y| {
        let far = ((x as f32 - 63.5).powi(2) + (y as f32 - 63.5).powi(2)).sqrt() / 64.0;
        let middle = ((0.24 - far) * 20.0).clamp(0.0, 1.0);
        let around = (1.0 - far).max(0.0).powi(2) * 0.75;
        let mixed = |low: f32, high: f32| (low + (high - low) * middle) as u8;
        let alpha = middle.max(around) * 255.0;
        image::Rgba([255, mixed(176.0, 246.0), mixed(84.0, 214.0), alpha as u8])
    });
    for (picture, name) in [
        (colors, "floor.png"),
        (normals, "floor_normal.png"),
        (glow.into(), "glow.png"),
    ] {
        picture
            .save(images.join(name))
            .map_err(|error| error.to_string())?;
    }
    robot.workspace().refresh();
    robot.empty_scene("circle")?;
    // One round in six seconds, so that a clip of 180 pictures has no end.
    robot.write(
        "scripts/circle.lua",
        "local Circle = { time = 0 }\n\nfunction Circle:update(dt)\n    self.time = self.time + dt\n    local turn = -self.time * math.pi / 3\n    self.entity.position = vec(math.cos(turn) * 3.4, math.sin(turn) * 2.6, 1)\nend\n\nreturn Circle\n",
    )?;
    let mut objects = vec![
        json!({ "kind": "Sprite", "name": "Floor", "position": [0.0, 0.0, -2.0], "components": {
            "Sprite": "(image: Some(\"images/floor.png\"), size: (21.4, 12.0))" }}),
        json!({ "kind": "Surroundings (2D)", "name": "Night", "components": {
            "Light2d": "(kind: Surroundings, color: (0.06, 0.09, 0.20))" }}),
        json!({ "kind": "Lamp (2D)", "name": "Lamp", "position": [3.4, 0.0, 1.0], "components": {
            "Light2d": "(color: (1.0, 0.70, 0.38), intensity: 2.1, range: 15.0, height: 1.5, softness: 0.2, shadows: 1.0, shadow_length: 18.0)",
            "Scripts": "[(file: \"scripts/circle.lua\")]" }}),
        json!({ "kind": "Sprite", "name": "Glow", "parent": "Lamp", "components": {
            "Sprite": "(image: Some(\"images/glow.png\"), size: (1.5, 1.5), unlit: true)" }}),
    ];
    for (name, picture, [x, y], [width, height], share) in [
        ("Crate", "crate", [0.0, 0.0], [2.3, 2.3], 0.92),
        ("Barrel", "barrel", [-6.1, 2.5], [1.8, 1.8], 0.86),
        ("Chest", "chest", [6.2, 2.4], [2.0, 1.42], 0.88),
        ("Small crate", "crate", [-5.8, -2.8], [1.6, 1.6], 0.92),
        ("Crab", "crab", [6.0, -2.7], [1.8, 1.48], 0.62),
    ] {
        objects.push(json!({ "kind": "Sprite", "name": name, "position": [x, y, 0.0], "components": {
            "Sprite": format!("(image: Some(\"images/{picture}.png\"), size: ({width:?}, {height:?}))"),
            "Shadow2d": format!("(size: Some(({:?}, {:?})))", width * share, height * share) }}));
    }
    robot.tool("objects_create", json!({ "objects": objects }))?;
    robot.workspace().start();
    robot.wait(20);
    robot.film_game(&folder.join("lamp-circle"), 180, false, |_, _| {})?;
    robot.workspace().stop();
    robot.wait(2);
    Ok(())
}

/// Films the editor while a level is painted, one frame after the other.
struct Painting(Film);

impl Painting {
    fn hold(&mut self, robot: &mut Robot, frames: u32) -> Done {
        for _ in 0..frames {
            robot.wait(1);
            self.0.add(robot.picture()?)?;
        }
        Ok(())
    }

    /// Moves the mouse there as a hand does, and films it.
    fn go(&mut self, robot: &mut Robot, to: Pos2, frames: u32) -> Done {
        let from = robot.pointer;
        for step in 1..=frames {
            let part = step as f32 / frames as f32;
            let part = part * part * (3.0 - 2.0 * part);
            robot.point(from + (to - from) * part);
            self.hold(robot, 1)?;
        }
        Ok(())
    }

    fn press(&mut self, robot: &mut Robot, spot: &str) -> Done {
        let at = robot.spot(spot)?;
        self.go(robot, at, 7)?;
        robot.click(at);
        self.hold(robot, 2)
    }

    fn stroke(&mut self, robot: &mut Robot, from: (i32, i32), to: (i32, i32)) -> Done {
        let (from, to) = (robot.tile(from.0, from.1)?, robot.tile(to.0, to.1)?);
        self.go(robot, from, 8)?;
        robot.button(true);
        if from != to {
            self.go(robot, to, 16)?;
        }
        robot.button(false);
        self.hold(robot, 3)
    }
}

/// A level is painted with tiles and played at once, and the window for tiles.
fn tiles(robot: &mut Robot, folder: &Path) -> Done {
    // With enough room next to the panel to see the level.
    (robot.size, robot.scale) = ((1440, 864), 1.3334);
    let done = paint_a_level(robot, folder);
    (robot.size, robot.scale) = (WINDOW, SHARP);
    done
}

fn paint_a_level(robot: &mut Robot, folder: &Path) -> Done {
    let recipe = Recipe::new("Painted level", Kind::TwoD, Game::Platformer);
    robot.make(folder, &recipe)?;
    let level = find_by_name(&robot.workspace().document, "Level").ok_or("no level")?;
    robot.workspace().select(level, false);
    robot.workspace().tool = crate::gizmo::Tool::Shape;
    let camera = &mut robot.workspace().camera;
    camera.look_at(Vec3::new(3.0, 0.5, 0.0), 3.4);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("tilemap.png"))?;
    let map = robot.workspace().painted_tilemap().ok_or("no tiles")?.1;
    let set = robot.workspace().document.levels.maps[&map].tileset.clone();
    robot.workspace().open_tileset(&set);
    robot.wait(SETTLE);
    let slope = robot.spot("cell slope")?;
    robot.click(slope);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("tileset.png"))?;
    robot.workspace().dialog = None;

    // From an empty map to a game that is played.
    let empty = crate::tiles::first_map(&set);
    robot.workspace().edit_map(level, |map| *map = empty);
    let camera = &mut robot.workspace().camera;
    camera.look_at(Vec3::new(-1.6, 0.8, 0.0), 3.0);
    robot.wait(SETTLE);
    let clip = folder.join("painting.mkv");
    let mut film = Painting(Film::new(&clip, robot.pixels())?);
    film.hold(robot, 10)?;
    film.press(robot, "tiles rectangle")?;
    film.press(robot, "tile grass")?;
    film.stroke(robot, (-5, -1), (9, -4))?;
    film.stroke(robot, (3, 0), (8, 0))?;
    film.press(robot, "tiles pencil")?;
    film.press(robot, "tile slope")?;
    film.stroke(robot, (2, 0), (2, 0))?;
    film.press(robot, "tile planks")?;
    film.stroke(robot, (5, 2), (7, 2))?;
    film.press(robot, "tiles rectangle")?;
    film.press(robot, "tile stone")?;
    film.stroke(robot, (4, -4), (8, -3))?;
    film.press(robot, "tiles pencil")?;
    for (tile, places) in [
        ("mushroom", &[(-1, 0)][..]),
        ("bush", &[(4, 1)]),
        ("flower", &[(-3, 0), (7, 1)]),
    ] {
        film.press(robot, &format!("tile {tile}"))?;
        for place in places {
            film.stroke(robot, *place, *place)?;
        }
    }
    robot.workspace().start();
    for frame in 0..130 {
        let world = &mut robot.workspace().shown().app.world;
        let mut objects = world.query::<(&Name, &GlobalTransform)>();
        let player = objects
            .iter(world)
            .find(|(name, _)| name.as_str() == "Player");
        let x = player.map_or(0.0, |(_, at)| at.0.w_axis.x);
        robot.key(KeyCode::KeyD, frame > 20 && x < 6.3);
        robot.key(KeyCode::Space, (1.0..1.7).contains(&x));
        robot.wait(1);
        film.hold(robot, 1)?;
    }
    film.0.finish()?;
    robot.workspace().stop();
    robot.wait(2);
    Ok(())
}

/// Things from the platformer in the light of a lamp that moves.
fn two_d(robot: &mut Robot, folder: &Path) -> Done {
    robot.make(folder, &Recipe::new("Lamps", Kind::TwoD, Game::Empty))?;
    let project = folder.join(format!("projects-{}/Lamps/images", std::process::id()));
    std::fs::create_dir_all(&project).map_err(|error| error.to_string())?;
    let from = Path::new("crates/real_demos/src/platformer/pictures");
    let read = |name: String| image::open(from.join(name)).map_err(|error| error.to_string());
    let save = |picture: &image::DynamicImage, name: String| {
        picture
            .save(project.join(name))
            .map_err(|error| error.to_string())
    };
    let mut sizes = std::collections::HashMap::new();
    for name in [
        "hut", "palm", "barrel", "crate", "rock", "ground_5", "chest", "crab",
    ] {
        let mut colors = read(format!("{name}.jpg"))?.into_rgba8();
        let alpha = read(format!("{name}_alpha.png"))?.into_luma8();
        for (pixel, alpha) in colors.pixels_mut().zip(alpha.pixels()) {
            pixel[3] = alpha[0];
        }
        let pixels = read(format!("{name}_pixel.png"))?;
        sizes.insert(
            name,
            [pixels.width() as f32 / 16.0, pixels.height() as f32 / 16.0],
        );
        save(&colors.into(), format!("{name}.png"))?;
        save(&pixels, format!("{name}_pixel.png"))?;
        save(
            &read(format!("{name}_normal.jpg"))?,
            format!("{name}_normal.png"),
        )?;
    }
    robot.workspace().refresh();
    robot.empty_scene("lamps")?;
    robot.write(
        "scripts/sway.lua",
        "local Sway = { time = 0 }\n\nfunction Sway:update(dt)\n    self.time = self.time + dt\n    local across = math.sin(self.time * 1.0472) * 5.2\n    self.entity.position = vec(across, 1.5 + math.cos(self.time * 2.0944) * 0.4, 1)\nend\n\nreturn Sway\n",
    )?;
    let mut objects = vec![
        json!({ "kind": "Sprite", "name": "Sky", "position": [0.0, 0.0, -50.0], "components": {
            "Sprite": "(size: (60.0, 30.0), color: (0.012, 0.02, 0.06, 1.0), unlit: true)" }}),
        json!({ "kind": "Surroundings (2D)", "name": "Night", "components": {
            "Light2d": "(kind: Surroundings, color: (0.07, 0.10, 0.22))" }}),
        json!({ "kind": "Lamp (2D)", "name": "Lamp", "position": [0.6, 1.4, 1.0], "components": {
            "Light2d": "(color: (1.0, 0.68, 0.34), intensity: 1.7, range: 9.0, softness: 0.35)",
            "Scripts": "[(file: \"scripts/sway.lua\")]" }}),
        json!({ "kind": "Sprite", "name": "Glow", "parent": "Lamp", "components": {
            "Sprite": "(size: (0.22, 0.22), color: (1.0, 0.86, 0.55, 1.0), unlit: true)" }}),
    ];
    // The path is this far above the middle of the ground's picture.
    let ground = -2.4;
    for (name, picture, x, z, shadow) in [
        ("Ground", "ground_5", -5.9, -1.0, None),
        ("More ground", "ground_5", 6.0, -1.1, None),
        ("Hut", "hut", -4.4, -3.0, None),
        ("Palm", "palm", 4.9, -3.0, None),
        ("Barrel", "barrel", -1.2, 0.0, Some([0.8, 0.95])),
        ("Crate", "crate", 1.7, 0.0, Some([0.95, 0.95])),
        ("Rock", "rock", 3.2, 0.0, Some([0.85, 0.6])),
    ] {
        let [width, height] = sizes[picture];
        let y = if picture == "ground_5" {
            // Ground is at 1.5 in a picture that reaches from -1.5 to 3.3.
            ground - 0.6
        } else {
            ground + height * 0.5 + 0.04
        };
        let mut parts = json!({ "Sprite":
            format!("(image: Some(\"images/{picture}.png\"), size: ({width:?}, {height:?}))") });
        if let Some([width, height]) = shadow {
            parts["Shadow2d"] = json!(format!("(size: Some(({width:?}, {height:?})))"));
        }
        objects.push(
            json!({ "kind": "Sprite", "name": name, "position": [x, y, z], "components": parts }),
        );
    }
    robot.tool("objects_create", json!({ "objects": objects }))?;
    let lamp = find_by_name(&robot.workspace().document, "Lamp").ok_or("no lamp")?;
    robot.workspace().select(lamp, false);
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("lights.png"))?;

    // What belongs to one picture, side by side.
    let mut whole = image::RgbaImage::from_pixel(1440, 480, image::Rgba([34, 37, 44, 255]));
    for (column, ending) in ["", "_normal", "_pixel"].into_iter().enumerate() {
        let picture = image::open(project.join(format!("hut{ending}.png")))
            .map_err(|error| error.to_string())?
            .resize_exact(440, 420, image::imageops::FilterType::Nearest);
        image::imageops::overlay(&mut whole, &picture, 20 + column as i64 * 480, 30);
    }
    whole
        .save(folder.join("maps.png"))
        .map_err(|error| error.to_string())?;

    robot.workspace().start();
    robot.wait(20);
    for (name, style) in [
        ("stylized", ArtStyle::Stylized),
        ("pixels", ArtStyle::PixelArt),
    ] {
        robot.workspace().shown().app.world.insert_resource(style);
        robot.save_game(&folder.join(format!("{name}.png")), CLIP, false)?;
    }
    let world = &mut robot.workspace().shown().app.world;
    world.insert_resource(ArtStyle::Stylized);
    // Once there and back again.
    robot.film_game(&folder.join("lamp"), 180, false, |_, _| {})?;
    robot.workspace().stop();
    robot.wait(2);
    lamp_circle(robot, folder, &project)
}

fn landscape(robot: &mut Robot, folder: &Path) -> Done {
    robot.coin_rush(folder)?;
    still(robot)?;
    let shot = |robot: &mut Robot, name: String| {
        robot.wait(20);
        robot.save_game(&folder.join(name), CLIP, false)
    };
    robot.workspace().start();
    robot.wait(30);
    let plain = {
        let world = &robot.workspace().shown().app.world;
        world.resource::<real_engine::render::Environment>().clone()
    };
    for preset in LookPreset::ALL {
        let world = &mut robot.workspace().shown().app.world;
        world
            .resource_mut::<real_engine::render::Environment>()
            .look = Look::preset(preset);
        shot(robot, format!("look-{preset:?}.png"))?;
    }
    robot.workspace().stop();
    robot.wait(2);
    // From the other side, where the shadows fall towards the camera.
    look_from(robot, [-4.2, 2.4, -2.6], -14.0)?;
    robot.tool(
        "object_change",
        json!({ "object": "Camera", "rotation": [-14.0, 218.0, 0.0] }),
    )?;
    robot.workspace().start();
    robot.wait(30);
    for (name, occlusion, shadow) in [("without", 0.0, 0.0), ("with", 1.0, 1.0)] {
        let world = &mut robot.workspace().shown().app.world;
        let mut environment = world.resource_mut::<real_engine::render::Environment>();
        *environment = plain.clone();
        environment.ambient_occlusion *= occlusion;
        environment.shadow_strength *= shadow;
        shot(robot, format!("shade-{name}.png"))?;
    }
    robot.workspace().stop();
    robot.wait(2);
    look_from(robot, [0.7, 1.7, 7.0], -5.0)?;
    for sky in SkyPreset::ALL {
        robot.workspace().document.set_sky(sky);
        robot.workspace().start();
        shot(robot, format!("sky-{}.png", sky.name()))?;
        robot.workspace().stop();
        robot.wait(1);
    }
    // Nothing selected shows the settings of the scene.
    robot.workspace().document.set_sky(SkyPreset::Fair);
    robot.size = (1200, 1700);
    robot.workspace().selection.clear();
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("environment.png"))?;
    robot.size = WINDOW;
    robot.wait(5);
    Ok(())
}

fn interface(robot: &mut Robot, folder: &Path) -> Done {
    robot.coin_rush(folder)?;
    robot.workspace().show = Some(Tab::Game);
    let play = find_by_name(&robot.workspace().document, "Play").ok_or("no button")?;
    robot.workspace().select(play, false);
    robot.wait(10);
    robot.save_picture(&folder.join("editor.png"))?;
    robot.workspace().content.folder = Some(AssetKind::Image);
    let menu = robot.spot("menu Create")?;
    robot.click(menu);
    robot.wait(8);
    robot.point(Pos2::new(220.0, 345.0));
    robot.wait(SETTLE);
    robot.save_picture(&folder.join("create.png"))?;
    robot.click(menu);
    robot.wait(3);

    // The arrow keys walk to the settings, change the volume, go back and start.
    robot.workspace().start();
    robot.wait(30);
    let press = [
        (15, KeyCode::ArrowDown),
        (30, KeyCode::ArrowDown),
        (45, KeyCode::ArrowDown),
        (62, KeyCode::Enter),
        (85, KeyCode::ArrowLeft),
        (95, KeyCode::ArrowLeft),
        (105, KeyCode::ArrowRight),
        (125, KeyCode::Escape),
        (150, KeyCode::Enter),
    ];
    robot.film_game(&folder.join("menu"), 240, true, |robot, frame| {
        for (at, key) in press {
            if at == frame {
                robot.key(key, true);
            } else if at + 3 == frame {
                robot.key(key, false);
            }
        }
    })?;
    robot.workspace().stop();
    robot.wait(2);
    Ok(())
}
