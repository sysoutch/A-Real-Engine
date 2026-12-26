//! The Library tab in all its states, and a game in which a figure walks into
//! everything on its first shelf.

use std::path::Path;

use egui::Pos2;

use super::Robot;
use crate::camera::Ray;
use crate::document::Id;
use crate::library::{Kind, Place, Shelf};
use crate::templates::{Game, Kind as Dimension, Recipe};
use crate::workspace::Tab;
use real_engine::prelude::*;
use real_engine::render::ArtStyle;

const SIZES: [(u32, u32); 3] = [(1600, 900), (1000, 700), (2560, 1200)];

pub fn tour(robot: &mut Robot, shop: &Path, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let recipe = Recipe::new("Library", Dimension::ThreeD, Game::Empty);
    robot.editor.create(&made.join("Library"), &recipe);
    robot.wait(3);
    let picture = |robot: &mut Robot, what: &str| {
        let size = robot.size.0;
        robot.save_picture(&folder.join(format!("{what}-{size}.png")))
    };
    // Nobody answers.
    robot.workspace().library.read_from(folder.join("nowhere"));
    robot.workspace().show = Some(Tab::Library);
    robot.until(|workspace| !workspace.library.is_looking())?;
    picture(robot, "offline")?;
    robot.workspace().library.read_from(shop.into());
    robot.until(|workspace| workspace.library.index.is_some())?;
    for size in SIZES {
        robot.size = size;
        let shown = &mut robot.workspace().library.shown;
        (shown.shelf, shown.picked, shown.low) = (Shelf::Everything, None, false);
        all_pictures(robot)?;
        picture(robot, "all")?;
        // Without room for the shelves they are in a menu.
        if let Ok(menu) = robot.spot("library shelves") {
            robot.click(menu);
            robot.wait(5);
            picture(robot, "menu")?;
            robot.click(menu);
        }
        for (what, kind, entry) in [
            ("play", Kind::Play, "locked-door"),
            ("models", Kind::Things, "chest"),
            ("nature", Kind::Nature, "grove"),
            ("sounds", Kind::Sounds, "gem-sound"),
            ("materials", Kind::Materials, "lava"),
        ] {
            robot.workspace().library.shown.picked = None;
            robot.workspace().library.shown.shelf = match what {
                "models" => Shelf::Models,
                _ => Shelf::Of(kind),
            };
            all_pictures(robot)?;
            robot.workspace().library.shown.picked = Some(entry.into());
            all_pictures(robot)?;
            picture(robot, what)?;
            robot.workspace().library.shown.picked = None;
        }
        let low = robot.spot("library low")?;
        robot.click(low);
        robot.workspace().library.shown.shelf = Shelf::Of(Kind::Vehicles);
        all_pictures(robot)?;
        picture(robot, "low")?;
        for word in ["winter", "zebra"] {
            robot.workspace().library.shown.search = word.into();
            all_pictures(robot)?;
            picture(robot, word)?;
        }
        robot.workspace().library.shown.search.clear();
    }
    robot.size = super::SIZE;
    by_mouse(robot, folder)?;
    play(robot, folder)?;
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}

/// What the pictures of the guide and the website show: nothing but entries of
/// the library on an empty island, with how far each is turned.
const CAMP: [(&str, [f32; 2], f32); 19] = [
    ("locked-door", [0.4, -5.2], 0.0),
    ("torch", [-1.9, -4.6], 0.0),
    ("torch", [2.7, -4.6], 0.0),
    ("grove", [-6.6, -5.6], 0.4),
    ("cherry-tree", [5.6, -5.4], 0.0),
    ("golden-tree", [8.2, -2.8], 0.0),
    ("campfire", [-1.3, 0.2], 0.0),
    ("explorer", [-3.0, -0.4], -1.9),
    ("hiker", [-0.4, -1.5], 2.7),
    ("farmer", [3.2, 0.6], 1.5),
    ("supplies", [-4.9, -1.6], 0.5),
    ("gold-chest", [2.4, -1.9], 3.5),
    ("key", [1.0, 1.0], 0.0),
    ("coin", [4.4, -2.6], 0.4),
    ("coin", [5.4, -2.1], 0.4),
    ("coin", [6.4, -1.6], 0.4),
    ("signpost", [5.2, 1.4], 0.4),
    ("water-barrel", [-5.6, 0.9], 0.0),
    ("mossy-rock", [-7.6, 0.2], 2.2),
];
const EYE: ([f32; 3], f32, f32) = ([0.2, 3.3, 9.6], 0.0, -0.24);

/// Pictures for the guide and the website.
pub fn camp(robot: &mut Robot, shop: &Path, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let recipe = Recipe::new("Camp", Dimension::ThreeD, Game::Empty);
    robot.editor.create(&made.join("Camp"), &recipe);
    robot.wait(3);
    let workspace = robot.workspace();
    let unwanted: Vec<_> = workspace.document.ids().to_vec();
    let unwanted: Vec<_> = unwanted
        .into_iter()
        .filter(|id| {
            let node = workspace.document.get(*id);
            node.is_some_and(|node| ["Box", "Ball", "Tree", "Bush", "Rock"].contains(&&*node.name))
        })
        .collect();
    workspace.document.remove(&unwanted);
    workspace.library.read_from(shop.into());
    workspace.show = Some(Tab::Library);
    robot.until(|workspace| workspace.library.index.is_some())?;
    for (entry, [x, z], turn) in CAMP {
        let above = Ray {
            origin: Vec3::new(x, 30.0, z),
            direction: Vec3::NEG_Y,
        };
        let ground = robot
            .workspace()
            .ground_at(&above)
            .map_or(0.0, |hit| hit.1.y);
        let at = Vec3::new(x, ground, z);
        robot.workspace().add_entry(entry, Place::At(at, None))?;
        robot.until(|workspace| workspace.library.added.is_some())?;
        let added = robot
            .workspace()
            .library
            .added
            .clone()
            .unwrap_or(Err("nothing".into()))?;
        let id = added.object.ok_or("nothing was placed")?;
        turn_to(robot, id, at, Quat::from_rotation_y(turn));
    }
    let (eye, yaw, pitch) = EYE;
    let document = &robot.workspace().document;
    let is_camera = |id: &Id| document.get(*id).is_some_and(|node| node.name == "Camera");
    let camera = document.ids().iter().copied().find(is_camera);
    let camera = camera.ok_or("there is no camera")?;
    let way = Quat::from_euler(EulerRot::YXZ, yaw, pitch, 0.0);
    turn_to(robot, camera, Vec3::from(eye), way);
    let workspace = robot.workspace();
    workspace.selection.clear();
    workspace.camera.turn_to(yaw, pitch);
    workspace.camera.look_at(Vec3::new(0.2, 0.9, -1.6), 3.4);
    workspace.library.shown.shelf = Shelf::Of(Kind::Play);
    workspace.library.shown.picked = Some("locked-door".into());
    all_pictures(robot)?;
    robot.wait(90);
    robot.save_picture(&folder.join("editor.png"))?;
    robot.size = (2560, 1440);
    for (what, style) in [
        ("stylized", ArtStyle::Stylized),
        ("low-poly", ArtStyle::LowPoly),
    ] {
        robot.workspace().start();
        robot.wait(2);
        let world = &mut robot.workspace().shown().app.world;
        world.insert_resource(style);
        robot.wait(150);
        robot.save_picture(&folder.join(format!("{what}.png")))?;
        robot.workspace().stop();
        robot.wait(5);
    }
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}

fn turn_to(robot: &mut Robot, id: Id, at: Vec3, turn: Quat) {
    robot.workspace().document.edit(id, |node| {
        let text = format!(
            "(translation: ({}, {}, {}), rotation: ({}, {}, {}, {}))",
            at.x, at.y, at.z, turn.x, turn.y, turn.z, turn.w
        );
        if let Ok(text) = real_scene::RawValue::from_ron(&text) {
            node.components.insert("Transform".into(), text.to_owned());
        }
    });
}

/// Waits until the pictures of what is shown are here.
fn all_pictures(robot: &mut Robot) -> Result<(), String> {
    robot.wait(3);
    robot.until(|workspace| !workspace.library.is_busy())?;
    robot.wait(12);
    Ok(())
}

/// Adds things as a user does.
fn by_mouse(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    robot.workspace().library.shown.shelf = Shelf::Of(Kind::Things);
    robot.workspace().library.shown.low = false;
    all_pictures(robot)?;
    let there = robot.workspace().document.ids().len();
    let expect = |robot: &mut Robot, more: usize, what: &str| {
        robot.until(|workspace| workspace.library.progress().is_none())?;
        robot.wait(5);
        match robot.workspace().document.ids().len() == there + more {
            true => Ok(()),
            false => Err(format!("{what} added nothing")),
        }
    };
    let from = robot.spot("entry campfire")?;
    let to = Pos2::new(super::SIZE.0 as f32 * 0.42, super::SIZE.1 as f32 * 0.42);
    robot.point(from);
    robot.button(true);
    for step in 1..=6 {
        robot.point(from + (to - from) * (step as f32 / 6.0));
    }
    robot.save_picture(&folder.join("dragged.png"))?;
    robot.button(false);
    expect(robot, 1, "dragging")?;
    let card = robot.spot("entry barrel")?;
    robot.click(card);
    robot.click(card);
    expect(robot, 2, "a double-click")?;
    let card = robot.spot("entry crate")?;
    robot.click(card);
    robot.wait(40);
    let add = robot.spot("entry add")?;
    robot.click(add);
    expect(robot, 3, "the button")?;
    robot.wait(60);
    robot.save_picture(&folder.join("added.png"))
}

/// Walks along the course, and says what happened.
const WALKER: &str = r#"
local Walker = {}

function Walker:start()
	self.goal = self.entity.position
	self:task(function() self:course() end)
end

function Walker:hurt(damage) self.pain = damage end

function Walker:walk(x)
	self.goal = vec(x, 0, 0)
	while math.abs(self.entity.position.x - x) > 0.15 do wait(0.02) end
end

local function check(right, what)
	print((right and "right: " or "WRONG: ") .. what)
end

function Walker:course()
	local me = self.entity
	local door, chest = find("Locked door"), find("Treasure chest")
	self:walk(-4.9)
	wait(1.2)
	check(door:get("Prop").open < 0.01, "the door is locked while the key is there")
	self:walk(3)
	wait(0.2)
	check(not find("Key"), "the key was taken")
	self:walk(-4.9)
	wait(1.2)
	check(door:get("Prop").open > 0.99, "the door is open")
	self:walk(11)
	check(door:get("Prop").open < 0.01, "the door shut again")
	check(not find("Coin"), "the coin was taken")
	check(find("Coins").text == "1", "the coin was counted")
	self:walk(14)
	wait(1.2)
	check(chest:get("Prop").open > 0.99, "the chest is open")
	check(#find_all("Coin") > 0, "coins came out of it")
	self:walk(18)
	wait(0.3)
	check(me.position.y > 2, "the spring throws high")
	self:walk(22)
	wait(2)
	me:teleport(vec(22, -20, 0))
	wait(0.5)
	check(me.position.y > -1 and me.position.y < 4, "the checkpoint brings back")
	self:walk(24.4)
	check(not self.pain, "nothing hurts before the spikes")
	self.goal = vec(26, 0, 0)
	wait(3.2)
	check(self.pain == 1, "the spikes hurt")
	self.goal = vec(29.5, 0, 0)
	for _ = 1, 200 do
		wait(0.02)
		if me.position.x < 20 then break end
	end
	self.goal = nil
	check(me.position:distance(find("Goal").position) < 2.5, "the portal leads to its goal")
	local platform = find("Moving platform")
	me:teleport(platform.position + vec(0, 1.6, 0))
	wait(0.6)
	local from, base = me.position, platform.position
	wait(1.6)
	local way, own = platform.position - base, me.position - from
	check(way:length() > 0.3 and (own - way):length() < 0.3, "the platform takes along " .. way.x .. " " .. own.x)
	local stone = find("Crumbling stone")
	local home = stone.position
	me:teleport(home + vec(0, 1.6, 0))
	wait(2)
	check(stone.position.y < home.y - 1, "the stone falls")
	wait(3.5)
	check((stone.position - home):length() < 0.05, "the stone is back")
	print("the course is over")
end

function Walker:fixed_update()
	local up = self.entity.velocity.y
	local x, z = 0, 0
	if self.goal then
		local way = self.goal - self.entity.position
		x = math.abs(way.x) > 0.1 and (way.x > 0 and 5 or -5) or 0
		z = math.max(math.min(way.z * 4, 3), -3)
	end
	self.entity.velocity = vec(x, up, z)
end

return Walker
"#;

/// Everything on the first shelf, where it stands and what is set.
const COURSE: [(&str, [f32; 3]); 11] = [
    ("key", [3.0, 0.0, 0.0]),
    ("locked-door", [-5.0, 0.0, -1.6]),
    ("coin", [10.0, 0.0, 0.0]),
    ("treasure-chest", [14.0, 0.0, -1.6]),
    ("spring", [18.0, 0.0, 0.0]),
    ("checkpoint", [22.0, 0.0, -1.6]),
    ("spike-trap", [26.0, 0.0, 0.0]),
    ("portal", [29.5, 0.0, 0.0]),
    ("moving-platform", [0.0, 0.0, 14.0]),
    ("crumbling-stone", [14.0, 0.0, 14.0]),
    ("lift", [24.0, 0.0, 14.0]),
];

fn play(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    {
        let workspace = robot.workspace();
        let old = workspace.document.ids().to_vec();
        workspace.document.remove(&old);
    }
    robot.wait(2);
    for (entry, [x, y, z]) in COURSE {
        let at = Place::At(Vec3::new(x, y, z), None);
        robot.workspace().add_entry(entry, at)?;
        robot.until(|workspace| workspace.library.added.is_some())?;
        robot
            .workspace()
            .library
            .added
            .clone()
            .unwrap_or(Err("nothing".into()))?;
    }
    let workspace = robot.workspace();
    workspace.project.write("scripts/walker.lua", WALKER)?;
    workspace.refresh();
    let mut make = |name: &str, parts: &[(&str, &str)]| -> Result<(), String> {
        let mut node = crate::document::Node {
            name: name.into(),
            ..Default::default()
        };
        for (component, text) in parts {
            let text = real_scene::RawValue::from_ron(text).map_err(|error| error.to_string())?;
            node.components
                .insert(component.to_string(), text.to_owned());
        }
        workspace.document.add(node);
        Ok(())
    };
    make(
        "Floor",
        &[
            ("MeshRenderer", "()"),
            ("Collider", "()"),
            (
                "Transform",
                "(translation: (12, -0.5, 0), scale: (60, 1, 16))",
            ),
        ],
    )?;
    make(
        "Player",
        &[
            ("MeshRenderer", "(mesh: \"capsule\")"),
            ("Collider", "(shape: Capsule(radius: 0.4, height: 1.8))"),
            ("CharacterController", "()"),
            ("Scripts", "[(file: \"scripts/walker.lua\")]"),
            ("Transform", "(translation: (0, 0.95, 0))"),
        ],
    )?;
    make("Coins", &[("UiText", "()")])?;
    make("Goal", &[("Transform", "(translation: (12, 0, 5))")])?;
    make(
        "Camera",
        &[
            ("Camera", "()"),
            (
                "Transform",
                "(translation: (8, 9, 22), rotation: (-0.22, 0, 0, 0.975))",
            ),
        ],
    )?;
    make(
        "Sun",
        &[
            ("DirectionalLight", "()"),
            ("Transform", "(rotation: (-0.42, 0.34, 0.17, 0.82))"),
        ],
    )?;
    // Where the portal leads.
    let ids = workspace.document.ids();
    let portal = ids.iter().find(|id| {
        workspace
            .document
            .get(**id)
            .is_some_and(|node| node.name == "Portal")
    });
    let portal = *portal.ok_or("there is no portal")?;
    workspace.document.edit(portal, |node| {
        let text = "[(file: \"library/portal/portal.lua\", values: {\"to\": Text(\"Goal\")})]";
        if let Ok(text) = real_scene::RawValue::from_ron(text) {
            node.components.insert("Scripts".into(), text.to_owned());
        }
    });
    robot.wait(5);
    robot.save_picture(&folder.join("course.png"))?;
    robot.workspace().start();
    for round in 0..70 {
        robot.wait(60);
        if round % 6 == 5 {
            robot.save_picture(&folder.join(format!("play-{round:02}.png")))?;
        }
        if crate::console::recent(300, false)
            .iter()
            .any(|(_, line, _)| line.contains("the course is over"))
        {
            break;
        }
    }
    let lines = crate::console::recent(300, false);
    for (level, line, times) in &lines {
        println!("{level} {times}x {line}");
    }
    robot.workspace().stop();
    match lines
        .iter()
        .any(|(_, line, _)| line.contains("the course is over"))
    {
        true => Ok(()),
        false => Err("the course was not finished".into()),
    }
}
