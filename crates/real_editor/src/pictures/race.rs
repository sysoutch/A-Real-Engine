//! Builds the race of `games/race` with the editor's own tools: the starter game Kart
//! with opponents, laps and a choice of looks, turned into fake 3D as a whole.

use std::path::Path;

use real_engine::prelude::*;
use serde_json::{json, Value};

use super::fake_3d::tool;
use super::{find_by_name, Robot};
use crate::templates::{self, Camera, Game, Kind, Platform, Recipe};

type Done = Result<(), String>;

const SCRIPTS: &str = "games/tools/race/scripts";
/// What only the starter game needs.
const NOT_NEEDED: [&str; 5] = ["Garage", "Driver", "Help", "Speed", "Ramp"];
/// Taking all pictures can last longer than the tool waits. It goes on where it was.
const TRIES: u32 = 4;
/// How high the middle of a car is above the road.
const MIDDLE: f32 = 0.5;

/// A car of the race: its kind, colors, size in meters, and where it starts.
struct Racer {
    driver: &'static str,
    car: &'static str,
    size: [f32; 3],
    place: [f32; 2],
    /// How far from the middle of the road it drives, and how well.
    side: f32,
    speed: f32,
}

const PLAYER: Racer = Racer {
    driver: "You",
    car: "(kind: Sports, width: 1.92, height: 1.2, length: 4.3, color: (0.62, 0.02, 0.01), accent: (0.87, 0.83, 0.75), stripes: Two, spoiler: true, solid: false)",
    size: [1.92, 0.7, 4.3],
    place: [-20.3, 14.0],
    side: 0.0,
    speed: 1.0,
};

const RIVALS: [Racer; 4] = [
    Racer {
        driver: "Mika",
        car: "(kind: Small, color: (0.01, 0.35, 0.37), accent: (0.87, 0.83, 0.75), stripes: One, rack: true, solid: false)",
        size: [1.65, 0.7, 3.4],
        place: [-23.8, 2.0],
        side: -1.4,
        speed: 0.92,
    },
    Racer {
        driver: "Jo",
        car: "(kind: OffRoad, color: (0.07, 0.30, 0.05), accent: (0.87, 0.83, 0.75), rack: true, solid: false)",
        size: [1.85, 0.7, 3.9],
        place: [-20.2, 2.0],
        side: 1.4,
        speed: 0.9,
    },
    Racer {
        driver: "Sam",
        car: "(kind: Pickup, color: (0.02, 0.09, 0.46), accent: (0.87, 0.83, 0.75), solid: false)",
        size: [1.95, 0.7, 5.0],
        place: [-23.8, 8.0],
        side: -0.6,
        speed: 0.88,
    },
    Racer {
        driver: "Robin",
        car: "(kind: Van, color: (0.90, 0.54, 0.01), accent: (0.02, 0.02, 0.03), solid: false)",
        size: [1.9, 0.7, 4.6],
        place: [-20.2, 8.0],
        side: 0.7,
        speed: 0.86,
    },
];

const PHYSICS: &str =
    "(top_speed: 22.0, acceleration: 11.0, grip: 1.9, stiffness: 2.0, travel: 0.12, lean: 0.25)";

pub fn project(robot: &mut Robot, folder: &Path) -> Done {
    let mut recipe = Recipe::new("Race", Kind::ThreeD, Game::Kart);
    recipe.default_camera = Some(Camera::ThirdPerson);
    recipe.platforms = vec![Platform::Desktop, Platform::Mobile];
    let place = folder.join("project");
    robot.editor.create(&place, &recipe);
    robot.wait(5);
    let project = &mut robot.workspace().project;
    let scripts = std::fs::read_dir(SCRIPTS).map_err(|error| error.to_string())?;
    for script in scripts.flatten() {
        let bytes = std::fs::read(script.path()).map_err(|error| error.to_string())?;
        let name = script.file_name().to_string_lossy().into_owned();
        project.write(&format!("scripts/{name}"), bytes)?;
    }
    // The scripts of the race ask for more actions than the starter game.
    let mut all = std::collections::BTreeMap::new();
    let scripts = std::fs::read_dir(place.join("scripts")).map_err(|error| error.to_string())?;
    for script in scripts.flatten() {
        let name = format!("scripts/{}", script.file_name().to_string_lossy());
        let text = std::fs::read_to_string(script.path()).map_err(|error| error.to_string())?;
        all.insert(name, text);
    }
    let actions = templates::input::file(&all).ok_or("no actions")?;
    project.write(templates::input::FILE, actions.into_bytes())?;
    robot.workspace().refresh();
    robot.wait(3);
    for name in NOT_NEEDED {
        while let Some(id) = find_by_name(&robot.workspace().document, name) {
            robot.workspace().document.remove(&[id]);
        }
    }
    cars(robot)?;
    interface(robot)?;
    robot.workspace().save();
    robot.workspace().selection.clear();
    robot.wait(10);
    // The spectators move, so pictures of them from all around would take more room than
    // everything else together. Nobody drives around them.
    let looks = json!({ "look": "Smooth", "size": "Small", "choices": { "Fan": "Flat picture", "Rock": "Flat picture" } });
    let mut made = Err(String::new());
    for _ in 0..TRIES {
        made = tool(robot, "scene_fake_3d", looks.clone());
        if made.is_ok() {
            break;
        }
    }
    made?;
    // Cars are what everybody looks at.
    for car in ["Player", "Rival", "Rival 2", "Rival 3", "Rival 4"] {
        let change =
            "(pixels_per_meter: 52, pixel_art: (pixels_per_meter: 12, colors: 28, outline: true))";
        tool(
            robot,
            "sprite_set",
            json!({ "sprite": car, "change": change }),
        )?;
    }
    robot.workspace().save();
    robot.wait(5);
    Ok(())
}

fn cars(robot: &mut Robot) -> Done {
    let body = |racer: &Racer| {
        let [x, y, z] = racer.size;
        json!({
            "Collider": format!("(shape: Box(size: ({x}, {y}, {z})), friction: 0.2)"),
            "CarPhysics": PHYSICS,
        })
    };
    let at = |racer: &Racer| json!([racer.place[0], MIDDLE, racer.place[1]]);
    tool(
        robot,
        "object_change",
        json!({ "object": "Player", "position": at(&PLAYER), "components": body(&PLAYER) }),
    )?;
    tool(
        robot,
        "object_change",
        json!({ "object": "Car", "components": { "Car": PLAYER.car } }),
    )?;
    let start = find_by_name(&robot.workspace().document, "Car").ok_or("no car")?;
    let below = robot
        .workspace()
        .document
        .get(start)
        .ok_or("no car")?
        .transform()
        .map_or(Vec3::ZERO, |place| place.translation);
    for racer in &RIVALS {
        let mut parts = body(racer);
        parts["RigidBody"] = json!("()");
        parts["TireMarks"] = json!("()");
        parts["Presence"] = json!("(radius: 1.6)");
        parts["Scripts"] = json!(format!(
            "[(file: \"scripts/rival.lua\", values: {{\"driver\": Text(\"{}\"), \"side\": Number({:?}), \"speed\": Number({:?})}})]",
            racer.driver, racer.side, racer.speed
        ));
        tool(
            robot,
            "objects_create",
            json!({ "objects": [{ "name": "Rival", "position": at(racer), "components": parts }] }),
        )?;
        let made = *robot.workspace().document.ids().last().ok_or("no rival")?;
        tool(
            robot,
            "objects_create",
            json!({ "objects": [{ "name": racer.driver, "parent": made, "position": below.to_array(),
                "components": { "Car": racer.car } }] }),
        )?;
    }
    Ok(())
}

const INK: &str = "(0.05, 0.02, 0, 1)";
const CARD: &str =
    "(color: (0.012, 0.018, 0.032, 0.9), corner: 20, border: 2, border_color: (1, 1, 1, 0.08))";
const LOOKS: [(&str, &str); 3] = [
    ("3D", "cube"),
    ("Smooth", "image"),
    ("Old games", "game-controller"),
];

fn interface(robot: &mut Robot) -> Done {
    let text = |text: &str, size: u32| format!("(text: \"{text}\", size: {size})");
    let element = |name: &str, parent: &str, parts: Value| json!({ "name": name, "parent": parent, "components": parts });
    let button = |name: &str, parent: &str, icon: &str, first: bool| {
        let (back, ink) = match first {
            true => ("(1, 0.62, 0.12, 1)", INK),
            false => ("(0.06, 0.075, 0.11, 1)", "(1, 1, 1, 1)"),
        };
        element(
            name,
            parent,
            json!({
            "UiElement": "(size: (0, 60))", "UiPanel": format!("(color: {back}, corner: 16)"),
            "UiText": format!("(text: \"{name}\", size: 24, color: {ink})"),
            "UiIcon": format!("(name: \"{icon}\", filled: true, size: 24, gap: 12, color: {ink})"),
            "UiButton": "(hover_color: (1, 1, 1, 0.2), pressed_color: (0, 0, 0, 0.2))" }),
        )
    };
    tool(
        robot,
        "object_change",
        json!({ "object": "Interface", "components": { "Scripts": "[(file: \"scripts/buttons.lua\")]" } }),
    )?;
    let mut all = vec![
        json!({ "name": "Race", "components": { "Scripts": "[(file: \"scripts/race.lua\"), (file: \"scripts/pause.lua\")]" } }),
        element(
            "Standing",
            "Interface",
            json!({
                "UiElement": "(anchor: TopLeft, position: (24, 20), size: (190, 0), padding: (20, 14))",
                "UiPanel": CARD, "UiList": "(gap: 2, align: Stretch)" }),
        ),
        element(
            "Place",
            "Standing",
            json!({ "UiElement": "()", "UiText": "(text: \"5th\", size: 48, color: (1, 0.72, 0.15, 1), align: Left)" }),
        ),
        element(
            "Lap",
            "Standing",
            json!({ "UiElement": "()", "UiText": "(text: \"Lap 1 of 3\", size: 22, align: Left)" }),
        ),
        element(
            "Time",
            "Standing",
            json!({ "UiElement": "()", "UiText": "(text: \"0:00.0\", size: 22, align: Left)" }),
        ),
        element(
            "Speed",
            "Standing",
            json!({ "UiElement": "()", "UiText": "(text: \"0 km/h\", size: 22, align: Left)" }),
        ),
        element(
            "Count",
            "Interface",
            json!({ "UiElement": "(anchor: Center, position: (0, -120), size: (400, 170))", "UiText": text("3", 150) }),
        ),
        element(
            "Looks",
            "Interface",
            json!({ "UiElement": "(anchor: Top, position: (0, 20), size: (0, 52), padding: (6, 6))", "UiPanel": CARD,
                "UiList": "(direction: Right, gap: 6)", "Scripts": "[(file: \"scripts/looks.lua\")]" }),
        ),
    ];
    for (name, icon) in LOOKS {
        all.push(element(
            name,
            "Looks",
            json!({
                "UiElement": "(size: (132, 40))", "UiPanel": "(color: (1, 1, 1, 0.08), corner: 14)",
                "UiText": text(name, 18), "UiIcon": format!("(name: \"{icon}\", filled: true, size: 20, gap: 8)"),
                "UiButton": "(keyboard: false)", "UiToggle": format!("(on: {}, one_of_many: true)", name == "Smooth") }),
        ));
    }
    all.extend([
        element("Result", "Interface", json!({
            "UiElement": "(anchor: Center, position: (0, 0), size: (340, 0), padding: (28, 24), visible: false)",
            "UiPanel": CARD, "UiList": "(gap: 12, align: Stretch)" })),
        element("Result title", "Result", json!({ "UiElement": "()", "UiText": "(text: \"You won!\", size: 40, color: (1, 0.72, 0.15, 1))" })),
        element("Result text", "Result", json!({ "UiElement": "()", "UiText": text("Your time", 24) })),
        button("Race again", "Result", "arrow-counter-clockwise", true),
        element("Pause", "Interface", json!({
            "UiElement": "(anchor: TopRight, position: (-24, 20), size: (56, 56))",
            "UiPanel": "(color: (0.02, 0.03, 0.05, 0.6), corner: 28)",
            "UiIcon": "(name: \"pause\", filled: true, size: 26)", "UiButton": "(keyboard: false)" })),
        element("Pause menu", "Interface", json!({
            "UiElement": "(fill: (1, 1), visible: false)", "UiPanel": "(color: (0, 0.005, 0.02, 0.6))" })),
        element("Pause card", "Pause menu", json!({
            "UiElement": "(anchor: Center, position: (0, 30), size: (340, 0), padding: (28, 26))",
            "UiPanel": CARD, "UiList": "(gap: 12, align: Stretch)" })),
        element("Paused", "Pause card", json!({ "UiElement": "(padding: (0, 6))", "UiText": text("Paused", 40) })),
        button("Continue", "Pause card", "play", true),
        button("Start again", "Pause card", "arrow-counter-clockwise", false),
        button("Quit", "Pause card", "sign-out", false),
    ]);
    // One after the other, as parents have to be there.
    for one in all {
        tool(robot, "objects_create", json!({ "objects": [one] }))?;
    }
    Ok(())
}

/// Plays the race that `project` made: every look, and a whole race driven by itself.
pub fn play(robot: &mut Robot, folder: &Path) -> Done {
    tool(robot, "game_start", json!({}))?;
    let mut seconds = 0.0;
    for (until, name, key) in [
        (1.0, "count", None),
        (6.0, "smooth", Some(KeyCode::KeyL)),
        (9.0, "old", Some(KeyCode::KeyL)),
        (12.0, "models", Some(KeyCode::KeyL)),
        (20.0, "later", None),
    ] {
        while seconds < until {
            robot.wait(1);
            seconds += 1.0 / 60.0;
        }
        robot.save_picture(&folder.join(format!("play-{name}.png")))?;
        if let Some(key) = key {
            for pressed in [true, false] {
                let world = &mut robot.workspace().shown().app.world;
                world.resource_mut::<Input>().set_key(key, pressed);
                robot.wait(2);
            }
        }
    }
    let stats = *robot.workspace().shown().app.world.resource::<FrameStats>();
    println!(
        "{} triangles, {} draw calls, {} MB of images",
        stats.triangles,
        stats.draws,
        stats.image_memory >> 20
    );
    tool(robot, "game_stop", json!({}))
}
