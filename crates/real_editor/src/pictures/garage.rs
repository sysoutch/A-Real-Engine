//! Pictures of choosing a car and driving it, in the kart presets.

use std::path::Path;

use real_engine::input::TouchPhase;
use real_engine::prelude::*;
use real_ui::UiState;

use super::Robot;
use crate::templates::{Camera, Game, Kind, Platform, Recipe};

const CARS: [(&str, u32); 6] = [
    ("Kart", 1),
    ("Small", 5),
    ("Sports", 3),
    ("Off-road", 4),
    ("Pickup", 6),
    ("Van", 7),
];

impl Robot {
    /// Players of the kart presets first choose a car. The first one will do.
    pub(super) fn drive_off(&mut self, recipe: &Recipe) {
        if recipe.game != Game::Kart {
            return;
        }
        self.wait(5);
        for down in [true, false] {
            let world = &mut self.workspace().shown().app.world;
            let mut input = world.resource_mut::<Input>();
            input.set_key(KeyCode::Enter, down);
            self.wait(2);
        }
    }

    /// Taps a button of the running game.
    pub(super) fn tap(&mut self, name: &str, size: (u32, u32)) -> Result<(), String> {
        let app = &mut self.workspace().shown().app;
        let mut named = app.world.query::<(Entity, &Name)>();
        let found = named
            .iter(&app.world)
            .find(|(_, other)| other.as_str() == name);
        let entity = found.ok_or(format!("no {name}"))?.0;
        let area = app.world.resource::<UiState>().area(entity);
        let at = area.ok_or(format!("{name} is not shown"))?.center();
        for phase in [TouchPhase::Started, TouchPhase::Ended] {
            let mut input = app.world.resource_mut::<Input>();
            input.set_touch(1, phase, at);
            let mut window = app.world.resource_mut::<WindowState>();
            (window.width, window.height) = size;
            app.tick(1.0 / 60.0);
        }
        Ok(())
    }

    fn hold(&mut self, keys: &[KeyCode], frames: u32) {
        for down in [true, false] {
            let app = &mut self.workspace().shown().app;
            for key in keys {
                app.world.resource_mut::<Input>().set_key(*key, down);
            }
            for _ in 0..if down { frames } else { 1 } {
                app.tick(1.0 / 60.0);
            }
        }
    }
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    for (kind, name) in [(Kind::ThreeD, "3d"), (Kind::TwoD, "2d")] {
        let mut recipe = Recipe::new(name, kind, Game::Kart);
        recipe.platforms = vec![Platform::Desktop, Platform::Mobile];
        if kind == Kind::ThreeD {
            recipe.camera = Some(Camera::Both);
        }
        robot.editor.create(&made.join(name), &recipe);
        robot.wait(3);
        robot.workspace().start();
        for (way, size) in [
            ("wide", (1280, 720)),
            ("square", (1024, 768)),
            ("phone", (1688, 780)),
            ("high", (780, 1688)),
        ] {
            let save = |robot: &mut Robot, what: &str| {
                // Laid out for this size, and once more by the script.
                for _ in 0..30 {
                    let app = &mut robot.workspace().shown().app;
                    let mut window = app.world.resource_mut::<WindowState>();
                    (window.width, window.height) = size;
                    app.tick(1.0 / 60.0);
                }
                robot.save_game(&folder.join(format!("{name}-{way}-{what}.jpg")), size, true)
            };
            save(robot, "choose")?;
            if way == "wide" {
                for (car, color) in CARS {
                    robot.tap(car, size)?;
                    robot.tap(&format!("Color {color}"), size)?;
                    save(robot, &format!("{car}-choose"))?;
                    robot.tap("Drive", size)?;
                    robot.hold(&[KeyCode::KeyW], 25);
                    robot.hold(&[KeyCode::KeyW, KeyCode::KeyD], 14);
                    save(robot, &format!("{car}-drive"))?;
                    if kind == Kind::ThreeD {
                        robot.hold(&[KeyCode::KeyV], 2);
                        save(robot, &format!("{car}-seat"))?;
                        robot.hold(&[KeyCode::KeyV], 2);
                    }
                    robot.hold(&[KeyCode::KeyC], 2);
                }
            }
            robot.tap("Drive", size)?;
            save(robot, "drive")?;
            robot.tap("Change car", size)?;
        }
        robot.workspace().stop();
        robot.wait(1);
    }
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}
