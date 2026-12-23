//! Pictures of every menu and every level, to look at after a change.

use real_engine::prelude::*;

use super::{bot, game, saves, LEVELS};
use crate::coin_rush::{places, shows};
use crate::tour::Tour;
use crate::{Camera, STEP};

impl Tour {
    /// The first menu, for somebody who finished this many levels.
    fn enter(&mut self, finished: usize, fingers: bool) {
        self.app = App::new();
        let app = &mut self.app;
        app.insert_resource(real_audio::Audio::silent());
        game(app);
        self.camera.prepare(app);
        app.world.resource_mut::<Input>().touch_device = fingers;
        app.insert_resource(saves(finished));
        self.wait(1.5);
    }

    fn mine(&mut self, level: usize) {
        self.press("Choose level");
        self.press(&format!("Level {}", level + 1));
        self.wait(1.2);
    }

    /// Lets the bot play, but not in menus.
    fn dig(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as u32 {
            if shows(&mut self.app.world, "Menu") {
                break;
            }
            bot(&mut self.app.world, 0.0);
            self.app.tick(STEP);
        }
        let mut input = self.app.world.resource_mut::<Input>();
        input.set_pad_axis(GamepadAxis::LeftStickX, 0.0);
        input.set_pad_axis(GamepadAxis::LeftStickY, 0.0);
    }

    /// Puts the hero somewhere, on the X and Y of the map file.
    fn put(&mut self, level: usize, x: f32, y: f32) {
        let map = LEVELS[level].1.lines();
        let high = map.filter(|line| line.starts_with('#')).count() as f32;
        let mut heroes = self.app.world.query::<(Entity, &Name, &mut Transform)>();
        for (_, name, mut place) in heroes.iter_mut(&mut self.app.world) {
            if name.as_str() == "Hero" {
                place.translation = Vec3::new(x + 0.5, high - y - 0.5, 0.0);
            }
        }
    }

    /// Carries the hero to everything that holds a letter.
    fn collect(&mut self, level: usize) {
        for name in ["Gem", "Chest"] {
            while let Some(place) = places(&mut self.app.world, name).first().copied() {
                let mut heroes = self.app.world.query::<(&Name, &mut Transform)>();
                for (name, mut hero) in heroes.iter_mut(&mut self.app.world) {
                    if name.as_str() == "Hero" {
                        hero.translation = (place.truncate() - Vec2::Y * 0.6).extend(0.0);
                    }
                }
                self.wait(0.3);
                if name == "Chest" {
                    break;
                }
            }
        }
        let map = LEVELS[level].1.lines().filter(|line| line.starts_with('#'));
        let door = map
            .enumerate()
            .find_map(|(y, line)| line.find('D').map(|x| (x, y)))
            .expect("every level has a door");
        // Not in the door yet, but where it is seen.
        self.put(level, door.0 as f32, door.1 as f32 + 3.0);
        self.wait(3.2);
        self.save(&format!("door-{}", level + 1));
        self.put(level, door.0 as f32, door.1 as f32 + 0.9);
        self.wait(0.9);
        self.save(&format!("cheer-{}", level + 1));
        self.wait(1.6);
    }
}

pub fn pictures(folder: &str, size: (u32, u32), fingers: bool) {
    // Mistakes in scripts should be visible.
    real_engine::show_log();
    let mut tour = Tour {
        app: App::new(),
        camera: Camera::new(folder, size),
    };
    tour.enter(0, fingers);
    tour.save("home-new");
    tour.press("Choose level");
    tour.save("levels-new");
    tour.press("Back");
    tour.press("Options");
    tour.save("settings");
    tour.press("Back");
    tour.press("Play");
    tour.wait(1.2);
    tour.save("level-1-start");
    tour.press("Pause");
    tour.save("pause");
    tour.press("Go on");
    for (level, stops) in STOPS.iter().enumerate() {
        tour.enter(level + 1, fingers);
        if level == 1 {
            tour.save("home-later");
            tour.press("Choose level");
            tour.save("levels-later");
            tour.press("Back");
        }
        tour.mine(level);
        tour.save(&format!("level-{}-0", level + 1));
        tour.wait(6.0);
        for (index, (x, y)) in stops.iter().enumerate() {
            tour.put(level, *x, *y);
            tour.wait(0.7);
            tour.save(&format!("level-{}-{}", level + 1, index + 1));
        }
        tour.collect(level);
        tour.save(&format!("done-{}", level + 1));
    }
    // Standing in front of a crab until it is over.
    tour.enter(0, fingers);
    tour.press("Play");
    tour.wait(1.0);
    for _ in 0..40 {
        if shows(&mut tour.app.world, "Lost") {
            break;
        }
        tour.put(0, 20.0, 18.0);
        tour.wait(0.5);
    }
    tour.save("lost");
    tour.enter(3, fingers);
    tour.save("home-all");
    tour.press("Choose level");
    tour.save("levels-all");
    tour.press("Back");
    tour.mine(2);
    tour.dig(7.0);
    tour.save("bot");
}

/// Places to look at in each level, on its map.
const STOPS: [&[(f32, f32)]; 3] = [
    &[
        (20.0, 20.0),
        (21.0, 10.0),
        (6.0, 11.0),
        (34.0, 8.0),
        (33.0, 20.0),
    ],
    &[
        (9.0, 13.0),
        (6.0, 14.0),
        (21.0, 22.0),
        (30.0, 5.0),
        (12.0, 5.0),
    ],
    &[
        (16.0, 20.0),
        (24.0, 19.0),
        (26.0, 11.0),
        (10.0, 4.0),
        (39.0, 13.0),
        (39.0, 24.0),
    ],
];
