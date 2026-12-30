//! A new scene under every time of the day, season and weather, set with the mouse.

use super::*;
use crate::workspace::Next;
use real_engine::prelude::{DayTime, Season, Weather};
use real_runtime::DayCycle;

pub(super) fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let project = folder.join(format!("day-{}", std::process::id()));
    robot.size = (1600, 900);
    let recipe = Recipe::new("day", Kind::ThreeD, Game::Shooter);
    robot.editor.create(&project, &recipe);
    robot.wait(20);
    let new = Next::NewScene("evening".into(), None);
    robot.workspace().go(new);
    robot.wait(20);
    robot.save_picture(&folder.join("new-scene.png"))?;
    let now = robot.workspace().document.day();
    now.ok_or("a new scene has no time of the day")?;

    let level = "scenes/main.scene.ron";
    robot.workspace().go(Next::Scene(level.into()));
    robot.wait(10);
    robot.workspace().document.set_day(Some(DayCycle {
        season: Season::Summer,
        weather: Weather::Fair,
        ..DayCycle::default()
    }));
    robot.wait(5);
    robot.workspace().selection.clear();
    robot.wait(20);
    for time in DayTime::ALL {
        let button = robot.spot(&format!("time {}", time.name()))?;
        robot.click(button);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("time-{}.png", time.name())))?;
        let day = robot.workspace().document.day();
        let day = day.ok_or("the time is gone")?;
        if DayTime::of(day.hour, day.season) != time {
            return Err(format!("{} gave {} o'clock", time.name(), day.hour));
        }
    }
    for (weather, season, hour) in [
        (Weather::Clear, Season::Spring, 9.0),
        (Weather::Overcast, Season::Autumn, 15.0),
        (Weather::Rain, Season::Autumn, 13.0),
        (Weather::Storm, Season::Summer, 17.0),
        (Weather::Snow, Season::Winter, 11.0),
        (Weather::Fog, Season::Autumn, 8.5),
        (Weather::Snow, Season::Winter, 22.0),
    ] {
        robot.workspace().document.set_day(Some(DayCycle {
            hour,
            season,
            weather,
            ..DayCycle::default()
        }));
        robot.wait(60);
        let name = format!("{}-{season:?}-{hour}.png", weather.name());
        robot.save_picture(&folder.join(name))?;
    }
    let off = robot.spot("time off")?;
    robot.click(off);
    robot.wait(10);
    if robot.workspace().document.day().is_some() {
        return Err("the time of the day is still there".into());
    }
    robot.save_picture(&folder.join("off.png"))?;
    for size in [(900, 640), (2560, 1440)] {
        robot.size = size;
        robot.wait(10);
        let button = robot.spot("time Evening")?;
        robot.click(button);
        robot.wait(20);
        robot.save_picture(&folder.join(format!("{}.png", size.0)))?;
    }
    // It goes on while the game runs.
    robot.size = (1600, 900);
    robot.workspace().document.set_day(Some(DayCycle {
        hour: 5.0,
        minutes: 0.2,
        weather: Weather::Rain,
        ..DayCycle::default()
    }));
    robot.press(egui::Key::P, egui::Modifiers::COMMAND);
    for part in 0..4 {
        robot.wait(150);
        robot.save_picture(&folder.join(format!("game-{part}.png")))?;
    }
    robot.workspace().stop();
    robot.wait(5);
    Ok(())
}
