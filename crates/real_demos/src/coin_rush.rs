//! The project in `games/coin_rush`, which is made of scenes and Lua scripts
//! only. Its files are built into the program, so it also runs in a browser.

#[cfg(not(target_arch = "wasm32"))]
pub mod tour;

use real_engine::prelude::*;
use real_physics::CharacterState;

macro_rules! project {
    ($folder:literal: $($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/", $folder, "/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project!["coin_rush":
    "project.ron",
    "scenes/main.scene.ron",
    "scenes/night_watch.scene.ron",
    "scenes/stepping_stones.scene.ron",
    "scenes/thin_ice.scene.ron",
    "scenes/volcano.scene.ron",
    "prefabs/chaser.prefab.ron",
    "prefabs/checkpoint.prefab.ron",
    "prefabs/coin.prefab.ron",
    "prefabs/coin_night.prefab.ron",
    "prefabs/floe.prefab.ron",
    "prefabs/player.prefab.ron",
    "prefabs/roller.prefab.ron",
    "prefabs/slab.prefab.ron",
    "prefabs/stone.prefab.ron",
    "prefabs/torch.prefab.ron",
    "prefabs/vent.prefab.ron",
    "materials/cinder.material.ron",
    "materials/cold_water.material.ron",
    "materials/floor.material.ron",
    "materials/grass.material.ron",
    "materials/hill.material.ron",
    "materials/evening_water.material.ron",
    "materials/ice.material.ron",
    "materials/islets.material.ron",
    "materials/lava.material.ron",
    "materials/night_water.material.ron",
    "materials/ruins.material.ron",
    "materials/sand.material.ron",
    "materials/shore.material.ron",
    "materials/snow.material.ron",
    "materials/water.material.ron",
    "images/island.png",
    "images/islets.png",
    "images/lava.png",
    "images/level_1.jpg",
    "images/level_2.jpg",
    "images/level_3.jpg",
    "images/level_4.jpg",
    "images/level_5.jpg",
    "images/ruins.png",
    "models/basalt.glb",
    "models/basalt_wide.glb",
    "models/beach.glb",
    "models/block_flat.glb",
    "models/block_flat_low.glb",
    "models/block_tall.glb",
    "models/block_tall_low.glb",
    "models/brazier.glb",
    "models/brazier_low.glb",
    "models/chaser.glb",
    "models/chaser_face.glb",
    "models/chaser_face_low.glb",
    "models/chaser_low.glb",
    "models/chest.glb",
    "models/chest_low.glb",
    "models/cinder.glb",
    "models/coin.glb",
    "models/coin_low.glb",
    "models/crate.glb",
    "models/crate_low.glb",
    "models/floe.glb",
    "models/hero.glb",
    "models/hero_low.glb",
    "models/ice.glb",
    "models/ice_block.glb",
    "models/islets.glb",
    "models/jetty.glb",
    "models/jetty_low.glb",
    "models/lava.glb",
    "models/rock.glb",
    "models/rock_low.glb",
    "models/ruin.glb",
    "models/ruin_low.glb",
    "models/ruins.glb",
    "models/shore.glb",
    "models/slab.glb",
    "models/snowfield.glb",
    "models/stone.glb",
    "models/vent.glb",
    "models/volcano.glb",
    "models/wall.glb",
    "fonts/title.ttf",
    "scripts/camera.lua",
    "scripts/chaser.lua",
    "scripts/checkpoint.lua",
    "scripts/coin.lua",
    "scripts/flow.lua",
    "scripts/game.lua",
    "scripts/interface.lua",
    "scripts/mover.lua",
    "scripts/player.lua",
    "scripts/roller.lua",
    "scripts/sinking.lua",
    "scripts/vent.lua",
    "sounds/music.ogg",
];

/// The first level with a simple menu, in JavaScript and TypeScript.
const JAVASCRIPT: &[(&str, &[u8])] = project!["coin_rush_javascript":
    "project.ron",
    "fonts/title.ttf",
    "images/island.png",
    "materials/floor.material.ron",
    "materials/grass.material.ron",
    "materials/hill.material.ron",
    "materials/sand.material.ron",
    "materials/shore.material.ron",
    "materials/water.material.ron",
    "models/beach.glb",
    "models/block_flat.glb",
    "models/block_flat_low.glb",
    "models/block_tall.glb",
    "models/block_tall_low.glb",
    "models/chaser.glb",
    "models/chaser_face.glb",
    "models/chaser_face_low.glb",
    "models/chaser_low.glb",
    "models/coin.glb",
    "models/coin_low.glb",
    "models/hero.glb",
    "models/hero_low.glb",
    "models/jetty.glb",
    "models/jetty_low.glb",
    "models/rock.glb",
    "models/rock_low.glb",
    "models/shore.glb",
    "prefabs/coin.prefab.ron",
    "scenes/main.scene.ron",
    "scripts/camera.js",
    "scripts/chaser.js",
    "scripts/coin.ts",
    "scripts/game.js",
    "scripts/interface.js",
    "scripts/player.js",
];

fn add(app: &mut App, files: &[(&str, &[u8])]) {
    let files = files
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// `games/coin_rush_javascript`.
pub fn game_in_javascript(app: &mut App) {
    add(app, JAVASCRIPT);
}

pub fn game(app: &mut App) {
    add(app, FILES);
}

/// The scenes of the levels, in their order.
pub const LEVELS: [&str; 5] = [
    "main",
    "stepping_stones",
    "thin_ice",
    "night_watch",
    "volcano",
];

/// What the bot does next.
#[derive(Clone, Copy)]
enum Go {
    /// Runs to a place.
    To(f32, f32),
    /// Jumps there from where it stands.
    Jump(f32, f32),
    /// Waits for the thing with this name that moves around a place, and jumps
    /// on it.
    Board(&'static str, f32, f32),
    /// Rides until the place is this close, at the same height or lower, and
    /// jumps there.
    Leave(f32, f32, f32, f32),
}

use Go::*;

/// Ways through the levels. The bot finds its own through the first one.
const WAYS: [&[Go]; 5] = [
    &[],
    &[
        To(-4.2, 12.6),
        To(4.4, 13.0),
        To(4.6, 9.4),
        // Over the island on the right with its block.
        Jump(7.4, 5.8),
        Jump(10.4, 1.6),
        To(15.8, -1.5),
        To(12.2, 0.6),
        Jump(12.2, -2.6),
        To(10.0, -4.2),
        Jump(8.6, -7.8),
        Jump(7.0, -11.0),
        Jump(4.4, -14.4),
        Jump(3.4, -17.0),
        To(-2.6, -16.6),
        To(-2.8, -14.2),
        // The one on the left, and back to the start.
        Jump(-5.4, -12.2),
        Jump(-7.8, -9.9),
        Jump(-10.0, -7.0),
        To(-11.0, -6.6),
        To(-15.6, -4.5),
        To(-9.6, -0.2),
        Jump(-8.6, 3.2),
        Jump(-6.8, 5.9),
        Jump(-4.0, 9.6),
        To(-0.4, 8.4),
        // Through the middle.
        Jump(-0.4, 5.0),
        Jump(0.9, 1.4),
        Jump(-0.9, -2.2),
        Jump(0.9, -5.8),
        Jump(-0.3, -9.4),
        Jump(0.4, -13.4),
    ],
    &[
        To(0.0, 8.6),
        To(-9.2, 5.4),
        To(-9.4, -1.5),
        To(-6.6, -1.0),
        Jump(0.6, -1.0),
        To(3.6, 1.0),
        Jump(10.6, 1.0),
        To(10.2, -1.6),
        To(1.0, -4.6),
        Board("Floe", 0.0, -9.0),
        Board("Floe", 0.0, -13.4),
        Leave(0.0, 0.0, -19.4, 6.1),
        To(4.6, -18.4),
        Jump(4.6, -20.8),
        To(0.0, -22.0),
        To(-5.5, -20.5),
    ],
    &[
        To(7.4, 8.2),
        To(-3.4, 6.4),
        Jump(-7.0, 6.4),
        To(-2.4, 6.4),
        To(0.0, 1.4),
        // The ball on the left.
        To(-3.4, 1.0),
        To(-12.2, 0.4),
        To(-12.4, -5.0),
        To(-6.8, -6.2),
        To(-6.6, 0.4),
        To(0.0, 1.4),
        To(1.0, 6.0),
        // The one on the right.
        To(5.0, 1.6),
        To(12.0, 2.2),
        To(12.4, -3.6),
        To(6.8, -5.0),
        To(6.4, 1.6),
        To(0.0, 1.4),
        // The one in the middle.
        To(6.4, 1.6),
        To(6.4, -7.2),
        To(3.2, -9.4),
        To(6.4, -7.2),
        To(3.4, -6.4),
        To(0.0, -5.4),
        To(-3.4, -6.4),
        To(-3.2, -9.4),
        To(-6.6, -7.0),
    ],
    &[
        To(-4.4, 13.6),
        To(-1.0, 10.4),
        Jump(-1.0, 7.0),
        Jump(4.2, 3.2),
        Jump(3.0, -0.9),
        To(3.0, -4.4),
        To(-0.4, -4.3),
        To(-3.2, -3.8),
        Jump(-7.2, -1.5),
        Jump(-8.6, -6.2),
        To(-9.0, -7.6),
        To(-7.8, -8.0),
        Board("Slab", -3.1, -8.2),
        Leave(2.6, 5.0, -8.6, 5.6),
        To(2.8, -7.7),
        To(7.5, -7.7),
        To(7.5, -11.2),
        To(7.0, -11.6),
        Jump(7.4, -14.0),
        To(6.6, -17.6),
        To(3.0, -20.4),
        To(-4.0, -20.0),
        To(-6.6, -16.8),
        Board("Slab", -9.7, -16.5),
        Leave(-13.2, 4.6, -16.5, 9.0),
    ],
];

/// What the bot remembers.
#[derive(Resource, Default)]
struct Memory {
    level: usize,
    next: usize,
    /// Where the level began.
    start: Vec3,
    /// How often it was hurt. It plays a little differently each time.
    tries: u32,
    player: Vec3,
    /// The jump for the current step was made, this many seconds ago.
    jumped: Option<f32>,
    /// And it left the ground.
    flew: bool,
    /// Seconds to stand still after it was hurt. Without that, each try meets the
    /// same dangers at the same time, and it never gets further.
    rest: f32,
}

pub(crate) fn places(world: &mut World, wanted: &str) -> Vec<Vec3> {
    world
        .query::<(&Name, &Transform)>()
        .iter(world)
        .filter(|(name, _)| name.as_str() == wanted)
        .map(|(_, transform)| transform.translation)
        .collect()
}

/// Whether an element of the interface with this name is shown.
pub(crate) fn shows(world: &mut World, wanted: &str) -> bool {
    let mut elements = world.query::<(&Name, &real_ui::UiElement)>();
    let mut found = elements.iter(world);
    found.any(|(name, element)| name.as_str() == wanted && element.visible)
}

/// Plays all levels, one after the other. In menus, it presses the first
/// button.
pub fn bot(world: &mut World, time: f32) {
    let menu = shows(world, "Menu");
    // One press chooses the button, and the next one uses it.
    let enter = menu && time > 1.0 && ((time * 5.0) as u32).is_multiple_of(2);
    world.resource_mut::<Input>().set_key(KeyCode::Enter, enter);
    let player = places(world, "Player").first().copied();
    let (Some(player), false) = (player, menu) else {
        world.get_resource_or_init::<Memory>().next = 0;
        return steer(world, Vec2::ZERO, false);
    };
    let scene = world.resource::<real_scene::Scenes>().current.clone();
    let level = LEVELS.iter().position(|name| scene.contains(name));
    let mut states = world.query::<(&CharacterState, &real_physics::Velocity)>();
    let (grounded, velocity, drift) = states
        .iter(world)
        .next()
        .map_or((false, Vec3::ZERO, Vec3::ZERO), |(state, body)| {
            (state.grounded, body.linear, state.ground_velocity)
        });

    let mut memory = world.get_resource_or_init::<Memory>();
    let level = level.unwrap_or_default();
    // Hurt, and back at the start.
    if memory.level != level || memory.player.distance(player) > 1.5 {
        // From a checkpoint, it goes on with what is closest.
        let same = memory.level == level && memory.start != Vec3::ZERO;
        let start = if same { memory.start } else { player };
        let tries = if same { memory.tries + 1 } else { 0 };
        let far = |step: &Go| {
            let (To(x, z) | Jump(x, z) | Board(_, x, z) | Leave(x, _, z, _)) = *step;
            Vec2::new(x - player.x, z - player.z).length()
        };
        let steps = WAYS[level].iter().enumerate();
        let closest = steps.min_by(|a, b| far(a.1).total_cmp(&far(b.1)));
        let closest = closest.filter(|_| start.distance(player) > 3.0);
        *memory = Memory {
            level,
            start,
            tries,
            next: closest.map_or(0, |(step, _)| step),
            rest: (tries % 7) as f32 * 0.3,
            ..Default::default()
        };
    }
    memory.player = player;
    if memory.rest > 0.0 {
        memory.rest -= crate::STEP;
        return steer(world, Vec2::ZERO, false);
    }
    if let Some(since) = &mut memory.jumped {
        *since += crate::STEP;
        memory.flew |= !grounded;
        // It did not get off the ground.
        if !memory.flew && memory.jumped > Some(0.2) {
            memory.jumped = None;
        }
    }
    let (next, jumped) = (memory.next, memory.jumped.is_some());
    let landed = memory.flew && grounded;
    if WAYS[level].is_empty() {
        return greedy(world, player, grounded);
    }
    // Coins that were missed are looked for on the way again.
    let Some(&step) = WAYS[level].get(next) else {
        world.resource_mut::<Memory>().next = 0;
        return;
    };
    let close = |name: &str, x: f32, z: f32, world: &mut World| {
        let all = places(world, name);
        let far = |place: &Vec3| Vec2::new(place.x - x, place.z - z).length();
        let found = all.into_iter().min_by(|a, b| far(a).total_cmp(&far(b)));
        found.unwrap_or(Vec3::new(x, 0.0, z))
    };
    let flat = |place: Vec3| Vec2::new(place.x - player.x, place.z - player.z);
    let coins = places(world, "Coin");
    // Something that is ridden passes a coin sooner or later.
    let passes = |way: Vec2| {
        coins.iter().any(|coin| {
            let at = flat(*coin);
            let same = (coin.y - player.y).abs() < 1.6 && at.y.abs() < 1.3;
            same && at.x.abs() < 6.0 && at.distance(way) > 2.0
        })
    };
    let (way, ready) = match step {
        To(x, z) => (Vec2::new(x - player.x, z - player.z), false),
        Jump(x, z) => (Vec2::new(x - player.x, z - player.z), true),
        Board(name, x, z) => {
            let place = close(name, x, z, world);
            let low = place.y < player.y - 0.2;
            let way = flat(place);
            (way, low && way.length() < 6.4 && !passes(way))
        }
        Leave(x, y, z, reach) => {
            let way = Vec2::new(x - player.x, z - player.z);
            (
                way,
                way.length() < reach && player.y > y - 1.2 && !passes(way),
            )
        }
    };
    let walks = matches!(step, To(..));
    let jump = !walks && grounded && !jumped && ready;
    // Over the spiky balls that come close.
    let balls = [places(world, "Chaser"), places(world, "Roller")].concat();
    let tries = world.resource::<Memory>().tries;
    // No two tries in a row are alike, or it would fail in the same way forever.
    let reach = 1.5 + (tries * 5 % 11) as f32 * 0.14;
    let near = |ball: &Vec3| (ball.y - player.y).abs() < 1.2 && flat(*ball).length() < reach;
    let hop = walks && grounded && balls.iter().any(near);
    // A coin has to be touched, and is not always on the first try.
    let left = coins.iter().any(|coin| flat(*coin).distance(way) < 0.8);
    let there = match (walks, left) {
        (true, true) => false,
        (true, false) => way.length() < 0.8,
        (false, _) => grounded && way.length() < 1.6,
    };
    let mut memory = world.resource_mut::<Memory>();
    if jump {
        (memory.jumped, memory.flew) = (Some(0.0), false);
    } else if landed || walks {
        (memory.jumped, memory.flew) = (None, false);
        memory.next += there as usize;
    }
    // On ice it brakes early.
    let goes = walks || jump || jumped;
    let icy = level == 2 && (-6.2..8.2).contains(&player.z);
    let slip = if icy { 0.36 } else { 0.0 };
    let mut want = way - Vec2::new(velocity.x, velocity.z) * slip;
    // A jump keeps the speed of what it began on, so it steers against that.
    if !grounded {
        want -= Vec2::new(drift.x, drift.z) / 18.0;
    }
    steer(
        world,
        if goes { want * 3.0 } else { Vec2::ZERO },
        jump || hop,
    );
}

/// Moves the stick of a gamepad, and holds the jump button.
fn steer(world: &mut World, way: Vec2, jump: bool) {
    let way = way.clamp_length_max(1.0);
    let mut input = world.resource_mut::<Input>();
    input.set_pad_axis(GamepadAxis::LeftStickX, way.x);
    input.set_pad_axis(GamepadAxis::LeftStickY, -way.y);
    input.set_key(KeyCode::Space, jump);
}

/// Walks to the closest coin and jumps where it is needed.
fn greedy(world: &mut World, player: Vec3, grounded: bool) {
    let flat = |place: Vec3| Vec2::new(place.x - player.x, place.z - player.z);
    let coins = places(world, "Coin");
    let far = |coin: &&Vec3| flat(**coin).length();
    let closest = coins.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    let way = closest.map_or(Vec2::ZERO, |coin| flat(*coin));
    let high = closest.is_some_and(|coin| coin.y > player.y + 0.8);
    let jumping = world.resource::<Input>().key(KeyCode::Space);
    let jump = grounded && high && way.length() < 3.4 && !jumping;
    steer(world, way * 6.0, jump);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The game without a window and sounds.
    fn started() -> App {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        app.insert_resource(real_script::Saves::default());
        app
    }

    fn text(app: &mut App, wanted: &str) -> String {
        let mut texts = app.world.query::<(&Name, &real_ui::UiText)>();
        let mut found = texts.iter(&app.world);
        let found = found.find(|(name, _)| name.as_str() == wanted);
        found.unwrap().1.text.clone()
    }

    /// Starts a level as the editor does, plays it, and looks at what follows.
    fn finishes(level: usize) {
        let mut app = started();
        let scene = format!("scenes/{}.scene.ron", LEVELS[level]);
        real_scene::change(&mut app.world, &scene).unwrap();
        let last = level + 1 == LEVELS.len();
        // It gets hurt many times in the later ones, and starts over. Getting past
        // the balls of the last one is luck.
        let done = crate::play(&mut app, bot, 600.0, |app| {
            shows(&mut app.world, if last { "Won" } else { "Done" })
        });
        let place = places(&mut app.world, "Player");
        let next = app.world.resource::<Memory>().next;
        let left = places(&mut app.world, "Coin");
        assert!(done, "{left:?} left, step {next}, at {place:?}");
        if !last {
            // The next one is open now, and starts.
            let next = LEVELS[level + 1];
            let there = crate::play(&mut app, bot, 8.0, |app| {
                app.world
                    .resource::<real_scene::Scenes>()
                    .current
                    .contains(next)
                    && !shows(&mut app.world, "Menu")
            });
            assert!(there);
        }
    }

    /// The game had one level at first, and saved its best time and the volume.
    #[test]
    fn players_who_come_back_keep_what_they_had() {
        let mut app = started();
        let mut saves = app.world.resource_mut::<real_script::Saves>();
        saves.write("best", &31.5.into()).unwrap();
        saves.write("volume", &0.25.into()).unwrap();
        app.tick(crate::STEP);
        app.tick(crate::STEP);
        assert_eq!(text(&mut app, "Play"), "Play level 2");
        let mut bars = app.world.query::<(&Name, &real_ui::UiBar)>();
        let mut volume = |app: &mut App, name: &str| {
            let bar = bars.iter(&app.world).find(|(bar, _)| bar.as_str() == name);
            bar.unwrap().1.value
        };
        assert_eq!(volume(&mut app, "Volume"), 0.25);
        assert_eq!(volume(&mut app, "Music"), 0.6);
    }

    /// The list at the top names every file of the project.
    #[test]
    fn no_file_is_missing() {
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/coin_rush");
        let project = real_runtime::Project::load(folder.as_ref()).unwrap();
        for (_, name) in project.assets() {
            let known = FILES.iter().any(|file| file.0 == name);
            assert!(known, "{name} is not in the list");
        }
    }

    /// Without a hop, without sliding, and without walking on the spot.
    #[test]
    fn the_hero_rides_on_all_that_moves() {
        let rides = [
            ("thin_ice", "Floe"),
            ("volcano", "Slab"),
            ("stepping_stones", "Stone"),
        ];
        for (level, name) in rides {
            let mut app = started();
            let scene = format!("scenes/{level}.scene.ron");
            real_scene::change(&mut app.world, &scene).unwrap();
            wait(&mut app, 0.5);
            let find = |app: &mut App, wanted: &str| {
                let mut names = app.world.query::<(Entity, &Name)>();
                let mut found = names.iter(&app.world);
                found.find(|(_, name)| name.as_str() == wanted).unwrap().0
            };
            let (hero, ride) = (find(&mut app, "Player"), find(&mut app, name));
            let over = places(&mut app.world, name)[0] + Vec3::Y * 1.6;
            app.world.get_mut::<Transform>(hero).unwrap().translation = over;
            wait(&mut app, 0.7);
            let apart = |app: &App| {
                let place = |entity| app.world.get::<GlobalTransform>(entity).unwrap();
                place(hero).translation() - place(ride).translation()
            };
            let from = places(&mut app.world, name)[0];
            let (first, mut went) = (apart(&app), 0.0_f32);
            for _ in 0..240 {
                app.tick(1.0 / 77.0);
                let state = app.world.get::<CharacterState>(hero).unwrap();
                assert!(state.grounded, "{name}: in the air");
                let far = apart(&app).distance(first);
                assert!(far < 0.01, "{name}: {far} away");
                let mut heroes = app.world.query::<&real_animation::Playback>();
                let mut states = heroes.iter(&app.world).filter_map(|hero| hero.current());
                assert!(!states.any(|state| state == "Move"), "{name}: it walks");
                let place = app.world.get::<Transform>(ride).unwrap().translation;
                went = went.max(place.distance(from));
                // Further down, the bank of the lake is in the way of its feet.
                if name == "Stone" && went > 0.5 {
                    break;
                }
            }
            assert!(went > 0.5, "{name} only went {went}");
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

    #[test]
    fn the_fourth_level_can_be_finished() {
        finishes(3);
    }

    #[test]
    fn the_fifth_level_can_be_finished() {
        finishes(4);
    }

    #[test]
    fn the_javascript_version_can_be_won_too() {
        can_be_won(game_in_javascript);
    }

    fn wait(app: &mut App, seconds: f32) {
        for _ in 0..(seconds / crate::STEP) as u32 {
            app.tick(crate::STEP);
        }
    }

    #[test]
    fn a_gamepad_and_fingers_can_play_too() {
        let mut app = started();
        wait(&mut app, 0.5);
        let press = |app: &mut App, button: GamepadButton| {
            for down in [true, false] {
                app.world.resource_mut::<Input>().set_pad(button, down);
                wait(app, 0.05);
            }
        };
        // The first press only chooses the first button.
        press(&mut app, GamepadButton::South);
        press(&mut app, GamepadButton::South);
        assert!(!shows(&mut app.world, "Menu"), "it did not start");
        press(&mut app, GamepadButton::Start);
        assert!(shows(&mut app.world, "Paused"));
        press(&mut app, GamepadButton::East);
        assert!(!shows(&mut app.world, "Menu"), "it did not go on");

        app.world.resource_mut::<Input>().touch_device = true;
        wait(&mut app, 1.5);
        let before = places(&mut app.world, "Player")[0];
        let mut names = app.world.query::<(Entity, &Name)>();
        let mut middle = |wanted: &str| {
            let mut found = names.iter(&app.world);
            let part = found.find(|(_, name)| name.as_str() == wanted).unwrap().0;
            let state = app.world.resource::<real_ui::UiState>();
            state.area(part).unwrap().center()
        };
        let (stick, jump) = (middle("Stick"), middle("Jump"));
        let mut touch = |finger, at| {
            let mut input = app.world.resource_mut::<Input>();
            input.set_touch(finger, real_engine::input::TouchPhase::Started, at);
        };
        touch(1, stick + Vec2::X * 60.0);
        touch(2, jump);
        wait(&mut app, 0.4);
        let after = places(&mut app.world, "Player")[0];
        assert!(after.x > before.x + 1.0, "from {before} to {after}");
        assert!(after.y > before.y + 1.0, "from {before} to {after}");
    }

    #[test]
    fn the_csharp_version_can_be_won_too() {
        if !real_script::dotnet::can_compile() {
            return eprintln!("skipped, because there is no .NET SDK");
        }
        let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/../../games/coin_rush_csharp");
        let project = real_runtime::Project::load(folder.as_ref()).unwrap();
        let files = project.assets().into_iter();
        let mut files: Vec<_> = files
            .map(|(_, name)| (name.clone(), project.read(&name).unwrap()))
            .collect();
        files.push(("project.ron".into(), project.read("project.ron").unwrap()));
        can_be_won(|app| real_runtime::add_files(app, files).unwrap());
    }

    /// Adding a function for scripts without its C# version would be easy to
    /// miss.
    #[test]
    fn csharp_knows_all_functions() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        let text = include_str!("../../real_script/csharp/Api.cs");
        for item in app.world.resource::<real_script::ScriptApi>().items() {
            let name = item.name;
            assert!(text.contains(&format!("\"{name}\"")), "{name} is missing");
        }
    }

    /// Functions work in JavaScript without being listed anywhere, but code
    /// editors need their types.
    #[test]
    fn typescript_knows_the_types_of_all_functions() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        app.add_plugin(real_runtime::plugin);
        let missing = real_script::without_types(app.world.resource());
        assert!(
            missing.is_empty(),
            "add {missing:?} to crates/real_script/src/js/types.rs"
        );
    }

    fn can_be_won(game: impl FnOnce(&mut App)) {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let mut fewest = usize::MAX;
        let mut lost_track = 0;
        let mut shown = std::collections::BTreeSet::new();
        let again = crate::play(&mut app, bot, 60.0, |app| {
            let left = places(&mut app.world, "Coin").len();
            lost_track += places(&mut app.world, "Player").is_empty() as u32;
            fewest = fewest.min(left);
            let mut heroes = app.world.query::<&real_animation::Playback>();
            let states = heroes.iter(&app.world).filter_map(|hero| hero.current());
            shown.extend(states.map(String::from));
            fewest == 0 && left == 8
        });
        assert!(again, "{fewest} coins could not be reached");
        assert_eq!(lost_track, 0);
        assert!(shown.iter().eq(["Idle", "Jump", "Move"]), "{shown:?}");
    }
}
