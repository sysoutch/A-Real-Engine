//! The project in `games/glyph_mine`: a dark mine whose whole world is made of
//! letters. Its files are built into the program, so it also runs in a browser.

mod bot;
#[cfg(not(target_arch = "wasm32"))]
pub mod tour;

pub use bot::bot;

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/glyph_mine/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "scenes/first_shaft.scene.ron",
    "scenes/lights_out.scene.ron",
    "scenes/rolling_stones.scene.ron",
    "prefabs/ball.prefab.ron",
    "prefabs/brazier.prefab.ron",
    "prefabs/burst_door.prefab.ron",
    "prefabs/burst_dust.prefab.ron",
    "prefabs/burst_fire.prefab.ron",
    "prefabs/burst_gem.prefab.ron",
    "prefabs/burst_hurt.prefab.ron",
    "prefabs/burst_shade.prefab.ron",
    "prefabs/burst_wood.prefab.ron",
    "prefabs/chest.prefab.ron",
    "prefabs/crab.prefab.ron",
    "prefabs/crate.prefab.ron",
    "prefabs/door.prefab.ron",
    "prefabs/drum.prefab.ron",
    "prefabs/gem.prefab.ron",
    "prefabs/hero.prefab.ron",
    "prefabs/interface.prefab.ron",
    "prefabs/letter.prefab.ron",
    "prefabs/ruin.prefab.ron",
    "prefabs/shade.prefab.ron",
    "prefabs/spikes.prefab.ron",
    "prefabs/torch.prefab.ron",
    "sounds/chest.wav",
    "sounds/crash.wav",
    "sounds/door.wav",
    "sounds/gem.wav",
    "sounds/gone.wav",
    "sounds/hurt.wav",
    "sounds/light.wav",
    "sounds/lose.wav",
    "sounds/music.ogg",
    "sounds/shade.wav",
    "sounds/spikes.wav",
    "sounds/step.wav",
    "sounds/tick.wav",
    "sounds/wake.wav",
    "sounds/win.wav",
    "sounds/wood.wav",
    "scripts/ascii.lua",
    "scripts/ball.lua",
    "scripts/brazier.lua",
    "scripts/camera.lua",
    "scripts/chest.lua",
    "scripts/crab.lua",
    "scripts/door.lua",
    "scripts/game.lua",
    "scripts/gem.lua",
    "scripts/hero.lua",
    "scripts/interface.lua",
    "scripts/letter.lua",
    "scripts/shade.lua",
    "scripts/spikes.lua",
    "scripts/spray.lua",
    "scripts/torch.lua",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// The scenes of the levels in their order, and the maps they are made from.
pub const LEVELS: [(&str, &str); 3] = [
    (
        "first_shaft",
        include_str!("../../../games/glyph_mine/levels/first_shaft.txt"),
    ),
    (
        "lights_out",
        include_str!("../../../games/glyph_mine/levels/lights_out.txt"),
    ),
    (
        "rolling_stones",
        include_str!("../../../games/glyph_mine/levels/rolling_stones.txt"),
    ),
];

/// What is saved after this many levels.
#[cfg(not(target_arch = "wasm32"))]
fn saves(finished: usize) -> real_script::Saves {
    let mut saves = real_script::Saves::default();
    let level = |number: usize| {
        real_script::map([
            ("best", (48.3 + number as f64 * 17.0).into()),
            ("letters", 6.0.into()),
        ])
    };
    let levels: Vec<real_script::Data> = (0..finished).map(level).collect();
    if !levels.is_empty() {
        saves
            .write("levels", &levels.into())
            .expect("these can be saved");
    }
    saves
}

#[cfg(test)]
mod tests {
    use real_ui::Text2d;

    use super::*;
    use crate::coin_rush::{places, shows};

    /// The game without a window and sounds, for somebody who finished this
    /// many levels before.
    fn started(finished: usize) -> App {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        app.insert_resource(saves(finished));
        app
    }

    /// Lets the bot play until `done` or the time is up.
    fn play(app: &mut App, seconds: f32, mut done: impl FnMut(&mut World) -> bool) -> bool {
        (0..(seconds / crate::STEP) as u32).any(|frame| {
            bot(&mut app.world, frame as f32 * crate::STEP);
            app.tick(crate::STEP);
            done(&mut app.world)
        })
    }

    /// Goes on with a level from the first menu, until the hero is out.
    fn finishes(level: usize) {
        let mut app = started(level);
        let (mut lost, mut menu) = (0, false);
        let done = play(&mut app, 240.0, |world| {
            let now = shows(world, "Lost");
            lost += (now && !menu) as u32;
            menu = now;
            shows(world, "Done")
        });
        let scene = app.world.resource::<real_scene::Scenes>().current.clone();
        let place = places(&mut app.world, "Hero");
        let left = places(&mut app.world, "Gem");
        assert!(
            done,
            "{scene}: at {place:?}, {left:?} left, lost {lost} times"
        );
        assert!(scene.contains(LEVELS[level].0), "{scene} is another level");
        println!("level {} is done, after {lost} lost rounds", level + 1);
        if let Some((next, _)) = LEVELS.get(level + 1) {
            // The next one is open now, and starts.
            let there = play(&mut app, 8.0, |world| {
                let scenes = world.resource::<real_scene::Scenes>();
                scenes.current.contains(next) && !shows(world, "Menu")
            });
            assert!(there, "{next} did not start");
        }
    }

    #[test]
    fn the_first_level_can_be_finished() {
        finishes(0);
    }

    #[test]
    fn the_second_level_can_be_finished() {
        finishes(1);
    }

    #[test]
    fn the_third_level_can_be_finished() {
        finishes(2);
    }

    /// On a fast screen there are several pictures between two steps of physics. The
    /// rock once met a crate there that it had already broken, and hung in its shaft.
    #[test]
    fn a_rock_breaks_crates_and_goes_back() {
        const FAST: f32 = 1.0 / 240.0;
        let mut app = started(2);
        play(&mut app, 8.0, |world| {
            let scenes = world.resource::<real_scene::Scenes>();
            scenes.current.contains("rolling_stones") && !shows(world, "Menu")
        });
        let put = |app: &mut App, at: Vec2| {
            let mut all = app.world.query::<(&Name, &mut Transform)>();
            for (name, mut place) in all.iter_mut(&mut app.world) {
                if name.as_str() == "Hero" {
                    place.translation = at.extend(0.0);
                }
            }
        };
        // It hangs above the shaft with the crates.
        let shaft = 40.0;
        let rock = |app: &mut App| {
            let rocks = places(&mut app.world, "Ball");
            let mut rocks = rocks
                .into_iter()
                .filter(|rock| (rock.x - shaft).abs() < 1.0);
            rocks.next().expect("a rock above the shaft").y
        };
        let home = rock(&mut app);
        let crates = places(&mut app.world, "Crate").len();
        put(&mut app, Vec2::new(shaft, home - 7.0));
        let mut lowest = home;
        for frame in 0..(14.0 / FAST) as u32 {
            app.tick(FAST);
            if frame == (0.4 / FAST) as u32 {
                put(&mut app, Vec2::new(shaft - 32.0, home - 14.5));
            }
            lowest = lowest.min(rock(&mut app));
        }
        assert!(
            places(&mut app.world, "Crate").len() < crates,
            "it broke none"
        );
        assert!(home - lowest > 13.0, "it only fell {}", home - lowest);
        let left = home - rock(&mut app);
        assert!(left < 0.1, "it still hangs {left} below its place");
    }

    /// The list at the top names every file of the project.
    #[test]
    fn no_file_is_missing() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/glyph_mine");
        let project = real_runtime::Project::load(folder.as_ref()).unwrap();
        for (_, name) in project.assets() {
            let known = FILES.iter().any(|file| file.0 == name);
            assert!(known, "{name} is not in the list");
        }
    }

    fn wait(app: &mut App, seconds: f32) {
        for _ in 0..(seconds / crate::STEP) as u32 {
            app.tick(crate::STEP);
        }
    }

    /// Everything that is seen in the world is text.
    #[test]
    fn the_world_is_made_of_letters() {
        let mut app = started(0);
        for (scene, _) in LEVELS {
            let scene = format!("scenes/{scene}.scene.ron");
            real_scene::change(&mut app.world, &scene).unwrap();
            wait(&mut app, 0.1);
            let mut texts = app.world.query::<&Text2d>();
            assert!(texts.iter(&app.world).count() > 30);
            let mut others = app
                .world
                .query_filtered::<(), (With<Sprite>, Without<Generated>)>();
            assert_eq!(others.iter(&app.world).count(), 0);
        }
    }

    /// So is everything on the screen: no icons, bars, borders or images.
    #[test]
    fn the_interface_is_made_of_letters() {
        use real_ui::{UiBar, UiButton, UiIcon, UiPanel, UiText};
        let mut app = started(1);
        wait(&mut app, 0.5);
        let world = &mut app.world;
        assert!(world.query::<&UiText>().iter(world).count() > 60);
        assert_eq!(world.query::<&UiIcon>().iter(world).count(), 0);
        for panel in world.query::<&UiPanel>().iter(world) {
            let dark = panel.color.truncate().max_element() < 0.01;
            assert!(dark && panel.border == 0.0 && panel.image.is_none());
        }
        for button in world.query::<&UiButton>().iter(world) {
            let colors = [button.hover_color, button.pressed_color, button.focus_color];
            assert!(colors.iter().all(|color| color.w == 0.0));
        }
        for bar in world.query::<&UiBar>().iter(world) {
            let colors = [bar.color, bar.knob_color, bar.focus_color];
            assert!(colors.iter().all(|color| color.w == 0.0));
        }
        let mut texts = world.query::<&UiText>();
        assert!(texts.iter(world).all(|text| text.text.is_ascii()));
    }
}
