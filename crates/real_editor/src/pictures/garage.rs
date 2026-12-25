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

    pub(super) fn hold(&mut self, keys: &[KeyCode], frames: u32) {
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

/// A drift around a corner and a jump over the ramp, picture after picture.
pub fn driving(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    use KeyCode::{KeyD, KeyW, Space};
    const SIZE: (u32, u32) = (1280, 720);
    let made = folder.join(format!("projects-{}", std::process::id()));
    // Which keys are held, for how many pictures.
    let drift: &[(&[KeyCode], u32)] = &[
        (&[KeyW], 5),
        (&[KeyW, KeyD, Space], 3),
        (&[KeyW, KeyD], 3),
        (&[KeyW], 4),
    ];
    // Over the ramp and on.
    let jump = [
        [-22.0, -9.0],
        [-18.0, -15.5],
        [-10.0, -17.4],
        [6.0, -17.4],
        [21.0, -13.0],
        [22.0, 0.0],
    ];
    for (kind, name, car) in [
        (Kind::ThreeD, "3d", "Sports"),
        (Kind::ThreeD, "3d-van", "Van"),
        (Kind::TwoD, "2d", "Kart"),
    ] {
        let mut recipe = Recipe::new(name, kind, Game::Kart);
        recipe.platforms = vec![Platform::Desktop];
        robot.editor.create(&made.join(name), &recipe);
        robot.wait(3);
        for drifts in [true, false] {
            if kind == Kind::TwoD && !drifts {
                continue;
            }
            robot.workspace().start();
            robot.wait(5);
            // The panel is laid out for the size of the picture first.
            for _ in 0..30 {
                let app = &mut robot.workspace().shown().app;
                let mut window = app.world.resource_mut::<WindowState>();
                (window.width, window.height) = SIZE;
                app.tick(1.0 / 60.0);
            }
            robot.tap(car, SIZE)?;
            robot.tap("Drive", SIZE)?;
            robot.wait(20);
            let mut picture = 0;
            for (keys, times) in drift.iter().take(if drifts { 9 } else { 0 }) {
                for _ in 0..*times {
                    robot.hold(keys, 14);
                    let file = format!("{name}-drift-{picture:02}.jpg");
                    robot.save_game(&folder.join(file), SIZE, true)?;
                    picture += 1;
                }
            }
            let mut corner = 0;
            for frame in 0..if drifts { 0 } else { 300 } {
                super::docs::drive(robot, &jump, &mut corner);
                robot.workspace().shown().app.tick(1.0 / 60.0);
                if frame >= 110 && frame % 8 == 0 {
                    let file = format!("{name}-jump-{frame:03}.jpg");
                    robot.save_game(&folder.join(file), SIZE, true)?;
                }
            }
            robot.workspace().stop();
            robot.wait(1);
        }
    }
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}
