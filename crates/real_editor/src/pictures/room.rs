//! What the scene shows of flat games and of interfaces, and tabs that fill the window or
//! the screen, used with the mouse and with keys.

use egui::{Key, Modifiers};

use super::outside::copy_folder;
use super::*;
use crate::alone::Room;
use crate::workspace::Tab;

/// Small, usual and large windows.
const SIZES: [(u32, u32); 3] = [(900, 640), (1600, 900), (2560, 1440)];

fn expect(robot: &mut Robot, room: Room, how: &str) -> Result<(), String> {
    match robot.workspace().alone.room {
        some if some == room => Ok(()),
        some => Err(format!("{how} gave {some:?} instead of {room:?}")),
    }
}

/// The scene tab of a project, or of all flat presets.
pub(super) fn flat(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let games = [
        ("empty", Game::Empty),
        ("jump", Game::Platformer),
        ("shooter", Game::Shooter),
        ("kart", Game::Kart),
        ("blocks", Game::Blocks),
        ("adventure", Game::Adventure),
        ("puzzle", Game::Puzzle),
    ];
    robot.size = (1600, 900);
    for (name, game) in games {
        let project = folder.join(format!("flat-{}-{name}", std::process::id()));
        robot
            .editor
            .create(&project, &Recipe::new(name, Kind::TwoD, game));
        robot.wait(20);
        robot.workspace().show = Some(Tab::Scene);
        robot.wait(10);
        robot.save_picture(&folder.join(format!("flat-{name}.png")))?;
    }
    Ok(())
}

pub(super) fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let parts = folder.join(format!("parts-{}", std::process::id()));
    copy_folder(Path::new("games/interface_parts"), &parts).map_err(|error| error.to_string())?;
    let coins = folder.join(format!("coins-{}", std::process::id()));
    copy_folder(Path::new("games/coin_rush"), &coins).map_err(|error| error.to_string())?;
    for size in SIZES {
        robot.size = size;
        let save = |robot: &mut Robot, name: &str| {
            robot.save_picture(&folder.join(format!("{}-{name}.png", size.0)))
        };
        robot.editor.open(&parts);
        robot.wait(20);
        save(robot, "1-scene-2d")?;
        let middle = robot.workspace().view_rect.center();
        robot.click(middle);
        robot.wait(5);
        save(robot, "2-selected")?;
        for (key, modifiers) in [(Key::F11, Modifiers::SHIFT), (Key::F11, Modifiers::SHIFT)] {
            robot.press(key, modifiers);
        }
        expect(robot, Room::Panel, "Shift+F11 twice")?;
        let tab = robot.spot("tab Scene")?;
        robot.wait(30);
        robot.point(tab);
        for _ in 0..2 {
            robot.button(true);
            robot.button(false);
        }
        robot.wait(10);
        expect(robot, Room::Window, "a double-click on the tab")?;
        robot.point(middle);
        save(robot, "3-scene-fills")?;
        let game = robot.spot("tab Game")?;
        robot.click(game);
        robot.wait(10);
        save(robot, "4-game-fills")?;
        let button = robot.spot("screen Game")?;
        robot.click(button);
        robot.wait(20);
        expect(robot, Room::Screen, "the button for the screen")?;
        save(robot, "5-game-screen")?;
        robot.point(middle);
        robot.wait(300);
        save(robot, "6-game-screen-later")?;
        robot.press(Key::Escape, Modifiers::NONE);
        expect(robot, Room::Window, "Escape")?;
        let button = robot.spot("fill Game")?;
        robot.click(button);
        robot.wait(10);
        expect(robot, Room::Panel, "the button for all panels")?;
        let view = robot.spot("menu View")?;
        robot.click(view);
        robot.wait(10);
        save(robot, "7-menu")?;
        robot.press(Key::Escape, Modifiers::NONE);
        for tab in ["Inspector", "Assets", "Hierarchy"] {
            let button = robot.spot(&format!("fill {tab}"))?;
            robot.click(button);
            robot.wait(20);
            robot.point(middle);
            save(robot, &format!("8-{tab}-fills"))?;
            robot.press(Key::F11, Modifiers::SHIFT);
            expect(robot, Room::Panel, "Shift+F11")?;
        }

        robot.editor.open(&coins);
        robot.wait(20);
        save(robot, "9-scene-3d")?;
        let button = robot.spot("interface")?;
        robot.click(button);
        robot.wait(10);
        save(robot, "10-scene-3d-interface")?;
        robot.press(Key::F11, Modifiers::NONE);
        robot.wait(10);
        expect(robot, Room::Screen, "F11")?;
        save(robot, "11-scene-screen")?;
        robot.press(Key::P, Modifiers::COMMAND);
        robot.wait(60);
        save(robot, "12-play-screen")?;
        robot.press(Key::Escape, Modifiers::NONE);
        expect(robot, Room::Screen, "Escape while the game has the keys")?;
        robot.workspace().stop();
        robot.wait(5);
        expect(robot, Room::Screen, "the end of the game")?;
        robot.press(Key::F11, Modifiers::NONE);
        expect(robot, Room::Panel, "F11 again")?;
        save(robot, "13-back")?;
    }
    Ok(())
}
