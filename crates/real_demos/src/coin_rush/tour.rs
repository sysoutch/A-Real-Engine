//! Pictures of every menu and every level, to look at after a change.

use real_engine::prelude::*;

use super::{bot, game, places, LEVELS};
use crate::tour::Tour;
use crate::{Camera, STEP};

impl Tour {
    /// A new game. `finished` is how many levels were finished before.
    fn start(&mut self, finished: usize, style: ArtStyle, fingers: bool) {
        self.app = App::new();
        let app = &mut self.app;
        app.insert_resource(real_audio::Audio::silent());
        game(app);
        self.camera.prepare(app);
        *app.world.resource_mut::<ArtStyle>() = style;
        app.world.resource_mut::<Input>().touch_device = fingers;
        let mut saves = real_script::Saves::default();
        let level = |number: usize| {
            real_script::map([
                ("best", (21.4 + number as f64 * 17.0).into()),
                ("coins", ([8, 10, 10, 12, 14][number] as f64).into()),
            ])
        };
        let levels: Vec<real_script::Data> = (0..finished).map(level).collect();
        if !levels.is_empty() {
            saves.write("levels", &levels.into()).unwrap();
        }
        app.insert_resource(saves);
        self.wait(1.0);
    }

    /// Lets the bot play.
    fn play(&mut self, seconds: f32) {
        for _ in 0..(seconds / STEP) as u32 {
            bot(&mut self.app.world, 0.0);
            self.app.tick(STEP);
        }
        super::steer(&mut self.app.world, Vec2::ZERO, false);
    }

    /// Brings all coins to the player.
    fn finish(&mut self) {
        let world = &mut self.app.world;
        let player = places(world, "Player")[0];
        let mut coins = world.query::<(&Name, &mut Transform)>();
        for (name, mut place) in coins.iter_mut(world) {
            if name.as_str() == "Coin" {
                place.translation = player;
            }
        }
        self.wait(1.0);
        self.save("party");
        self.wait(2.5);
    }

    fn level(&mut self, number: usize) {
        self.press("Choose level");
        self.press(&format!("Level {}", number + 1));
        self.wait(2.0);
    }
}

pub fn pictures(folder: &str, size: (u32, u32), style: ArtStyle, fingers: bool) {
    let camera = Camera::new(folder, size);
    let mut tour = Tour {
        app: App::new(),
        camera,
    };
    tour.start(0, style, fingers);
    tour.save("home-new");
    tour.press("Choose level");
    tour.save("levels-new");
    tour.press("Back");
    tour.press("Play");
    tour.wait(1.0);
    tour.save("level-1-start");
    tour.press("Pause");
    tour.save("pause");
    tour.press("Pause settings");
    tour.save("settings");
    tour.press("Back");
    tour.press("Go on");
    tour.play(5.0);
    tour.save("level-1-later");
    tour.finish();
    tour.save("done-first");
    for number in 1..LEVELS.len() {
        tour.start(number + 1, style, fingers);
        if number == 2 {
            tour.save("home-later");
            tour.press("Choose level");
            tour.save("levels-later");
            tour.press("Back");
        }
        tour.level(number);
        tour.save(&format!("level-{}-start", number + 1));
        for (index, seconds) in [7.0, 7.0, 8.0].into_iter().enumerate() {
            tour.play(seconds);
            tour.save(&format!("level-{}-{}", number + 1, index + 1));
        }
        if number == 1 {
            tour.finish();
            tour.save("done-again");
        }
    }
    tour.start(5, style, fingers);
    tour.press("Choose level");
    tour.save("levels-all");
    tour.press("Back");
    tour.level(4);
    tour.finish();
    tour.save("won");
}

/// Every level from above without the interface, for the choice of levels.
/// With `aside`, the camera is turned to the left by so many degrees.
pub fn cards(folder: &str, size: (u32, u32), aside: Option<f32>) {
    let mut camera = Camera::new(folder, size);
    camera.aside = aside;
    let mut tour = Tour {
        app: App::new(),
        camera,
    };
    for number in 0..LEVELS.len() {
        tour.start(5, ArtStyle::default(), false);
        tour.level(number);
        tour.press("Pause");
        tour.press("Main menu");
        tour.wait(4.0);
        let world = &mut tour.app.world;
        let mut elements = world.query::<(&Name, &mut real_ui::UiElement)>();
        for (name, mut element) in elements.iter_mut(world) {
            element.visible &= name.as_str() != "Interface";
        }
        tour.save(&format!("level_{}", number + 1));
    }
}

/// What the hero leaves behind while it runs, close up: prints and dust.
pub fn steps(folder: &str, style: ArtStyle) {
    let camera = Camera::new(folder, (1280, 720));
    let mut tour = Tour {
        app: App::new(),
        camera,
    };
    for number in 0..LEVELS.len() {
        tour.start(5, style, false);
        tour.level(number);
        let world = &mut tour.app.world;
        let mut elements = world.query::<&mut real_ui::UiElement>();
        for mut element in elements.iter_mut(world) {
            element.visible = false;
        }
        for (index, seconds) in [1.6, 1.4, 1.9].into_iter().enumerate() {
            tour.play(seconds);
            let world = &mut tour.app.world;
            let Some(&player) = places(world, "Player").first() else {
                continue;
            };
            let mut cameras =
                world.query_filtered::<&mut Transform, With<real_engine::prelude::Camera>>();
            for mut place in cameras.iter_mut(world) {
                *place = Transform::from_translation(player + Vec3::new(1.6, 2.6, 4.2))
                    .looking_at(player - Vec3::Y * 0.7, Vec3::Y);
            }
            let name = format!("level_{}_{index}", number + 1);
            tour.camera.save(&mut tour.app, &name);
        }
    }
}
