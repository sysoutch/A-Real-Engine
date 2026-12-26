//! The Library tab in all its states, and a game in which a figure walks into
//! everything on its first shelf.

use std::path::Path;

use egui::Pos2;

use super::Robot;
use crate::library::{Kind, Place};
use crate::templates::{Game, Kind as Dimension, Recipe};
use crate::workspace::Tab;
use real_engine::prelude::*;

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
        (shown.kind, shown.picked, shown.low) = (None, None, false);
        all_pictures(robot)?;
        picture(robot, "all")?;
        for (what, kind, entry) in [
            ("play", Kind::Play, "locked-door"),
            ("nature", Kind::Nature, "grove"),
            ("sounds", Kind::Sounds, "gem-sound"),
            ("materials", Kind::Materials, "lava"),
        ] {
            robot.workspace().library.shown.picked = None;
            robot.workspace().library.shown.kind = Some(kind);
            all_pictures(robot)?;
            robot.workspace().library.shown.picked = Some(entry.into());
            all_pictures(robot)?;
            picture(robot, what)?;
            robot.workspace().library.shown.picked = None;
        }
        let low = robot.spot("library low")?;
        robot.click(low);
        robot.workspace().library.shown.kind = Some(Kind::Vehicles);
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

/// Waits until the pictures of what is shown are here.
fn all_pictures(robot: &mut Robot) -> Result<(), String> {
    robot.wait(3);
    robot.until(|workspace| !workspace.library.is_busy())?;
    robot.wait(12);
    Ok(())
}

/// Adds things as a user does.
fn by_mouse(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    robot.workspace().library.shown.kind = Some(Kind::Things);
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
        let mut node = crate::document::Node::default();
        node.name = name.into();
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
