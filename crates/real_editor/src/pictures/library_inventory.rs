//! The inventory of the library in new projects: what lies on the ground, the quick bar and the
//! window in every theme, in windows of many sizes and on phones, and in 2D.

use std::path::Path;

use super::{library_systems, Robot};
use crate::library::build::{PICTURES, QUALITY, SIZE};
use crate::templates::{Angle, Camera, Game, Kind as Dimension, Recipe};
use real_engine::input::TouchPhase;
use real_engine::prelude::*;
use real_engine::render::ArtStyle;
use real_runtime::ThemeFile;
use real_script::{Data, ScriptEvent, ScriptEvents};
use real_ui::{UiState, THEMES};

const DESKTOP: (u32, u32) = (1280, 720);
const SIZES: [(u32, u32); 3] = [(1920, 1080), (1024, 768), (2560, 1080)];
/// Twice as large as in the library, for smooth edges.
const CARD: (u32, u32) = (SIZE.0 * 2, SIZE.1 * 2);
const PHONES: [((u32, u32), &str); 2] = [((1688, 780), "wide"), ((780, 1688), "high")];

pub fn tour(robot: &mut Robot, shop: &Path, folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|error| error.to_string())?;
    let mut recipe = Recipe::new("Inventory", Dimension::ThreeD, Game::Platformer);
    recipe.camera = Some(Camera::Both);
    recipe.angle = Some(Angle::Free);
    library_systems::put(robot, &recipe, ("inventory", 4.0), shop, folder)?;
    robot.workspace().start();
    robot.wait(30);
    let picture = |robot: &mut Robot, name: &str, size| {
        robot.game_size(size);
        robot.save_game(&folder.join(format!("{name}.png")), size, true)
    };
    picture(robot, "ground", DESKTOP)?;
    robot.hold(&[KeyCode::KeyW], 60);
    picture(robot, "taken", DESKTOP)?;
    for (item, count) in [
        ("Healing potion", 7.0),
        ("Bread", 14.0),
        ("Herb", 33.0),
        ("Log", 5.0),
        ("Torch", 2.0),
        ("Old key", 1.0),
    ] {
        send(robot, "add", vec![Data::from(item), Data::from(count)])?;
    }
    picture(robot, "quick bar", DESKTOP)?;
    robot.hold(&[KeyCode::KeyI], 2);
    picture(robot, "nothing chosen", DESKTOP)?;
    // One stack is chosen, and the mouse rests on another one.
    mouse(robot, 1, Some(true))?;
    mouse(robot, 1, Some(false))?;
    mouse(robot, 2, None)?;
    for theme in THEMES {
        let theme_file = ThemeFile::ready_made(theme).ok_or("no such theme")?;
        let world = &mut robot.workspace().shown().app.world;
        real_runtime::use_theme(world, &theme_file);
        picture(robot, &format!("window {theme}"), DESKTOP)?;
    }
    let midnight = ThemeFile::ready_made(THEMES[0]).ok_or("no such theme")?;
    real_runtime::use_theme(&mut robot.workspace().shown().app.world, &midnight);
    // What the library shows of it.
    for (name, style) in PICTURES {
        let world = &mut robot.workspace().shown().app.world;
        world.insert_resource(style);
        robot.wait(20);
        let drawn = folder.join(format!("{name}.png"));
        robot.game_size(CARD);
        robot.save_game(&drawn, CARD, true)?;
        small(&drawn, &shop.join("entries/inventory").join(name))?;
    }
    let world = &mut robot.workspace().shown().app.world;
    world.insert_resource(ArtStyle::Stylized);
    robot.wait(20);
    for size in SIZES {
        picture(robot, &format!("window {}x{}", size.0, size.1), size)?;
    }
    robot.game_size(DESKTOP);
    mouse(robot, 3, Some(true))?;
    mouse(robot, 14, None)?;
    picture(robot, "pulled", DESKTOP)?;
    mouse(robot, 14, Some(false))?;
    picture(robot, "let go", DESKTOP)?;
    robot.hold(&[KeyCode::KeyI], 2);
    send(robot, "drop", vec![Data::from(1.0)])?;
    robot.wait(10);
    picture(robot, "dropped", DESKTOP)?;
    // Seen through the player's eyes, where the camera holds the mouse.
    robot.hold(&[KeyCode::KeyV], 2);
    robot.wait(40);
    picture(robot, "first person bar", DESKTOP)?;
    robot.hold(&[KeyCode::KeyI], 2);
    picture(robot, "first person", DESKTOP)?;
    robot.hold(&[KeyCode::KeyI], 2);
    robot.hold(&[KeyCode::KeyV], 2);
    robot.wait(40);
    pad(robot, GamepadButton::RightThumb);
    pad(robot, GamepadButton::DPadRight);
    picture(robot, "gamepad", DESKTOP)?;
    pad(robot, GamepadButton::East);
    picture(robot, "gamepad bar", DESKTOP)?;

    let world = &mut robot.workspace().shown().app.world;
    let mut input = world.resource_mut::<Input>();
    input.touch_device = true;
    input.remove_pad(1);
    for (size, name) in PHONES {
        robot.game_size(size);
        robot.tap("Open", size)?;
        robot.wait(10);
        picture(robot, &format!("phone {name}"), size)?;
        let (from, to) = (slot_at(robot, 1)?, slot_at(robot, 9)?);
        finger(robot, TouchPhase::Started, from);
        finger(robot, TouchPhase::Moved, to);
        picture(robot, &format!("phone {name} pulled"), size)?;
        finger(robot, TouchPhase::Ended, to);
        finger(robot, TouchPhase::Started, to);
        finger(robot, TouchPhase::Ended, to);
        picture(robot, &format!("phone {name} chosen"), size)?;
        robot.tap("Close", size)?;
        robot.wait(10);
        picture(robot, &format!("phone {name} bar"), size)?;
    }
    robot.workspace().stop();

    let flat = Recipe::new("Inventory in 2D", Dimension::TwoD, Game::Adventure);
    library_systems::put(robot, &flat, ("inventory", 0.0), shop, folder)?;
    robot.workspace().start();
    robot.wait(30);
    picture(robot, "2d", DESKTOP)?;
    for (level, line, times) in crate::console::recent(100, false) {
        println!("{level} {times}x {line}");
    }
    robot.workspace().stop();
    Ok(())
}

fn send(robot: &mut Robot, name: &'static str, arguments: Vec<Data>) -> Result<(), String> {
    let world = &mut robot.workspace().shown().app.world;
    let mut named = world.query::<(Entity, &Name)>();
    let mut all = named.iter(world);
    let found = all.find(|(_, name)| name.as_str() == "Inventory");
    let target = found.ok_or("there is no inventory")?.0;
    let event = ScriptEvent {
        target,
        name,
        arguments,
    };
    world.resource_mut::<ScriptEvents>().0.push(event);
    robot.wait(2);
    Ok(())
}

fn small(from: &Path, to: &Path) -> Result<(), String> {
    let picture = image::open(from).map_err(|error| error.to_string())?;
    let (wide, high) = SIZE;
    let picture = picture.resize_exact(wide, high, image::imageops::FilterType::Lanczos3);
    let file = std::fs::File::create(to).map_err(|error| error.to_string())?;
    image::codecs::jpeg::JpegEncoder::new_with_quality(file, QUALITY)
        .encode_image(&picture.to_rgb8())
        .map_err(|error| error.to_string())
}

fn pad(robot: &mut Robot, button: GamepadButton) {
    for down in [true, false] {
        let app = &mut robot.workspace().shown().app;
        let mut input = app.world.resource_mut::<Input>();
        input.add_pad(1, "Pad");
        input.set_pad_of(1, button, down);
        robot.wait(4);
    }
}

/// Not with frames of the editor, whose tab has another size than the phone.
fn finger(robot: &mut Robot, phase: TouchPhase, at: Vec2) {
    let app = &mut robot.workspace().shown().app;
    app.world.resource_mut::<Input>().set_touch(1, phase, at);
    for _ in 0..4 {
        app.tick(1.0 / 60.0);
    }
}

fn slot_at(robot: &mut Robot, number: usize) -> Result<Vec2, String> {
    let app = &mut robot.workspace().shown().app;
    let mut named = app.world.query::<(Entity, &Name)>();
    let state = app.world.resource::<UiState>();
    let all = named
        .iter(&app.world)
        .filter(|(_, name)| name.as_str() == "Slot");
    let mut areas: Vec<_> = all.filter_map(|(entity, _)| state.area(entity)).collect();
    areas.sort_by(|a, b| (a.min.y, a.min.x).partial_cmp(&(b.min.y, b.min.x)).unwrap());
    let area = areas.get(number).ok_or(format!("no slot {number}"))?;
    Ok(area.center())
}

/// Moves the mouse onto a slot, counted among those that are shown, and presses or lets go its
/// button there.
fn mouse(robot: &mut Robot, number: usize, press: Option<bool>) -> Result<(), String> {
    let at = slot_at(robot, number)?;
    let app = &mut robot.workspace().shown().app;
    let mut input = app.world.resource_mut::<Input>();
    input.cursor = at;
    app.tick(1.0 / 60.0);
    if let Some(down) = press {
        let mut input = app.world.resource_mut::<Input>();
        input.set_mouse(MouseButton::Left, down);
        app.tick(1.0 / 60.0);
        app.tick(1.0 / 60.0);
    }
    Ok(())
}
