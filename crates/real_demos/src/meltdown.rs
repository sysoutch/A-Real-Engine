//! The project in `games/meltdown`: a quarry where crystals are locked up in
//! rock, and four weapons that melt it. Its files are built into the program,
//! so it also runs in a browser.

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/meltdown/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "materials/crystal.material.ron",
    "materials/quarry.material.ron",
    "materials/stone.material.ron",
    "models/crystal.glb",
    "prefabs/crystal.prefab.ron",
    "scenes/main.scene.ron",
    "scripts/controls.lua",
    "scripts/crystal.lua",
    "scripts/first_person.lua",
    "scripts/game.lua",
    "scripts/interface.lua",
    "scripts/pause.lua",
    "scripts/touch.lua",
    "scripts/walk.lua",
    "scripts/weapon.lua",
    "terrain/quarry.terrain",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// The first moments are for looking around.
const START: f32 = 1.2;
/// Seconds with each weapon.
const TURN: f32 = 5.0;

/// Goes to the nearest crystal in a straight line and melts what is in its
/// way, with one weapon after the other.
pub fn bot(world: &mut World, time: f32) {
    let mut places = world.query::<(&Name, &GlobalTransform)>();
    let named = |wanted: &'static str| {
        move |(name, place): (&Name, &GlobalTransform)| (name.as_str() == wanted).then_some(place.0)
    };
    let Some(eye) = places.iter(world).find_map(named("Camera")) else {
        return;
    };
    let from = eye.w_axis.truncate();
    // Those that were found wait far below.
    let crystals = places.iter(world).filter_map(named("Crystal"));
    let next = crystals
        .map(|place| place.w_axis.truncate())
        .filter(|crystal| crystal.y > -100.0)
        .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    let (mut turn, mut is_aimed, mut is_far) = (Vec2::ZERO, false, false);
    if let Some(crystal) = next.filter(|_| time > START) {
        let way = crystal - from;
        let seen = eye.inverse().transform_vector3(way).normalize_or_zero();
        let side = seen.x.atan2(-seen.z);
        // In small circles, so that the hole gets wide enough.
        let circle = Vec2::from_angle(time * 2.0) * (0.35 + 0.35 * (time * 0.8).sin())
            / way.length().max(1.0);
        turn = Vec2::new(side + circle.x, seen.y.clamp(-1.0, 1.0).asin() + circle.y) * 4.0;
        is_aimed = side.abs() < 0.3;
        is_far = way.with_y(0.0).length() > 3.2;
    }
    let mut input = world.resource_mut::<Input>();
    input.set_pad_axis(GamepadAxis::RightStickX, turn.x.clamp(-1.0, 1.0));
    input.set_pad_axis(GamepadAxis::RightStickY, turn.y.clamp(-1.0, 1.0));
    input.set_key(KeyCode::KeyW, is_aimed && is_far);
    input.set_mouse(MouseButton::Left, is_aimed);
    let keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
    ];
    let turn = ((time - START).max(0.0) / TURN) as usize % keys.len();
    for (index, key) in keys.into_iter().enumerate() {
        input.set_key(key, index == turn);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use real_engine::glam::UVec3;
    use real_terrain::{Form, Layer, Start, StartShape};

    #[test]
    fn crystals_are_melted_out_of_the_rock() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let left = |app: &mut App| {
            let mut crystals = app.world.query::<(&Name, &GlobalTransform)>();
            let crystals = crystals.iter(&app.world);
            let is_left = |(name, place): &(&Name, &GlobalTransform)| {
                name.as_str() == "Crystal" && place.0.w_axis.y > -100.0
            };
            crystals.filter(is_left).count()
        };
        crate::play(&mut app, bot, START, |_| false);
        assert_eq!(left(&mut app), 5);
        let mut time = 0.0;
        let done = crate::play(&mut app, bot, 45.0, |app| {
            time += crate::STEP;
            left(app) < 4
        });
        assert!(done, "{} are left", left(&mut app));
        println!("two crystals after {time:.1} seconds");
    }

    /// The menu of `pause.lua`, which Gem digger has too.
    #[test]
    fn a_pause_lets_go_of_the_mouse() {
        for game in [game, crate::gem_digger::game] {
            let mut app = App::new();
            app.insert_resource(real_audio::Audio::silent());
            game(&mut app);
            // Whether the menu is seen, everything stands still, and the mouse is free.
            let mut step = |change: &dyn Fn(&mut World)| {
                change(&mut app.world);
                app.tick(crate::STEP);
                let mut elements = app.world.query::<(&Name, &real_ui::UiElement)>();
                let menu = elements
                    .iter(&app.world)
                    .find(|(name, _)| name.as_str() == "Pause menu");
                let state = [
                    menu.unwrap().1.visible,
                    app.world.resource::<Time>().scale == 0.0,
                    !app.world.resource::<WindowState>().cursor_locked,
                ];
                assert!(state[0] == state[1] && state[1] == state[2], "{state:?}");
                state[0]
            };
            fn press(world: &mut World, key: KeyCode, down: bool) {
                world.resource_mut::<Input>().set_key(key, down);
            }
            fn hold(world: &mut World, held: bool) {
                world.resource_mut::<WindowState>().cursor_held = held;
            }
            step(&|_| {});
            for key in [KeyCode::KeyP, KeyCode::Escape] {
                assert!(!step(&|world| press(world, key, false)));
                assert!(step(&|world| press(world, key, true)));
                assert!(step(&|world| press(world, key, false)));
                assert!(!step(&|world| press(world, key, true)));
                step(&|world| press(world, key, false));
            }
            // A browser takes the mouse, and the key arrives a little later.
            assert!(!step(&|world| hold(world, true)));
            assert!(step(&|world| hold(world, false)));
            assert!(step(&|world| press(world, KeyCode::Escape, true)));
            step(&|world| press(world, KeyCode::Escape, false));
            for _ in 0..20 {
                assert!(step(&|_| {}));
            }
            assert!(!step(&|world| press(world, KeyCode::Escape, true)));
        }
    }

    /// Writes the ground of the game anew.
    #[test]
    #[ignore = "writes into games/meltdown"]
    fn quarry() {
        let mut ground = real_terrain::make(&Start {
            shape: StartShape::Flat,
            size: UVec3::new(3, 2, 3),
            ..Default::default()
        });
        let v = Vec3::new;
        let mut fill = |form: Form| ground.fill(&form, 0.8, Layer::Rock).is_some();
        for (at, size) in [
            (v(0.0, 2.6, -20.0), v(50.0, 7.6, 12.0)),
            (v(0.0, 2.2, 22.5), v(50.0, 6.4, 11.0)),
            (v(19.0, 2.0, 0.0), v(12.0, 6.6, 50.0)),
            (v(-19.5, 2.8, 0.0), v(12.0, 8.4, 50.0)),
        ] {
            assert!(fill(Form::Box { at, size }));
        }
        // Higher places behind, and loose corners.
        for (x, y, z, radius) in [
            (-9.0, 5.5, -20.0, 4.5),
            (8.0, 6.0, -21.0, 5.0),
            (19.0, 5.0, -11.0, 4.5),
            (20.0, 5.0, 8.0, 4.0),
            (-20.0, 6.0, -8.0, 5.0),
            (-19.0, 6.0, 9.0, 4.0),
            (-13.0, 1.0, -13.5, 3.5),
            (12.5, 0.8, -13.0, 3.0),
            (12.0, 0.5, 15.5, 3.5),
            (-13.0, 0.8, 15.0, 3.2),
        ] {
            let at = v(x, y, z);
            assert!(fill(Form::Ball { at, radius }));
        }
        for (at, size) in [
            (v(0.0, 1.7, -15.8), v(3.0, 3.4, 5.4)),
            (v(15.0, 1.7, -2.0), v(5.4, 3.4, 3.0)),
        ] {
            assert!(ground.dig(&Form::Box { at, size }, 0.2).is_some());
        }
        // No grass where people dig.
        for x in -4..=4 {
            for z in -4..=4 {
                ground.paint(v(x as f32 * 5.0, 0.0, z as f32 * 5.0), 4.5, Layer::Sand);
            }
        }
        let place = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../games/meltdown/terrain/quarry.terrain"
        );
        std::fs::write(place, ground.to_bytes()).unwrap();
    }
}
