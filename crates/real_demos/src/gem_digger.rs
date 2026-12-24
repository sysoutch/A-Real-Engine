//! The project in `games/gem_digger`: a river with a rock arch and tunnels,
//! where crystals are hidden in the rock and players dig for them. Its files
//! are built into the program, so it also runs in a browser.

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/gem_digger/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "materials/cliffs.material.ron",
    "materials/gem.material.ron",
    "materials/grass.material.ron",
    "materials/handle.material.ron",
    "materials/head.material.ron",
    "materials/lake.material.ron",
    "materials/sand.material.ron",
    "models/brazier.glb",
    "models/brazier_low.glb",
    "models/gem.glb",
    "models/pickaxe.glb",
    "models/pine.glb",
    "models/pine_low.glb",
    "models/rock.glb",
    "models/rock_low.glb",
    "prefabs/gem.prefab.ron",
    "prefabs/torch.prefab.ron",
    "scenes/main.scene.ron",
    "scripts/aim.lua",
    "scripts/controls.lua",
    "scripts/crosshair.lua",
    "scripts/digger.lua",
    "scripts/first_person.lua",
    "scripts/game.lua",
    "scripts/gem.lua",
    "scripts/interface.lua",
    "scripts/touch.lua",
    "scripts/walk.lua",
    "terrain/cliffs.terrain",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Goes to the nearest crystal in a straight line, through whatever is in its
/// way. The first moments are for looking at the river.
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
    let gems = places.iter(world).filter_map(named("Gem"));
    let gems = gems.map(|place| place.w_axis.truncate());
    let next = gems
        .filter(|gem| gem.y > -100.0)
        .min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)));
    let (mut turn, mut busy) = (Vec2::ZERO, false);
    if let Some(gem) = next.filter(|_| time > START) {
        let way = eye
            .inverse()
            .transform_vector3(gem - from)
            .normalize_or_zero();
        let side = way.x.atan2(-way.z);
        // Up and down too, so that the way gets as high as the player.
        let nod = (time * 2.6).sin() * 0.45 - 0.1;
        turn = Vec2::new(side, way.y.clamp(-1.0, 1.0).asin() + nod) * 3.0;
        busy = side.abs() < 0.3;
    }
    let mut input = world.resource_mut::<Input>();
    input.set_pad_axis(GamepadAxis::RightStickX, turn.x.clamp(-1.0, 1.0));
    input.set_pad_axis(GamepadAxis::RightStickY, turn.y.clamp(-1.0, 1.0));
    input.set_key(KeyCode::KeyW, busy);
    input.set_mouse(MouseButton::Left, busy);
    // Out of the water and over small steps.
    input.set_key(KeyCode::Space, busy && time.fract() < 0.7);
}

const START: f32 = 1.5;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crystals_are_dug_out_of_the_rock() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let left = |app: &mut App| {
            let mut gems = app.world.query::<(&Name, &GlobalTransform)>();
            let gems = gems.iter(&app.world);
            gems.filter(|(name, place)| name.as_str() == "Gem" && place.0.w_axis.y > -100.0)
                .count()
        };
        crate::play(&mut app, bot, START, |_| false);
        assert_eq!(left(&mut app), 7);
        let mut found = 0.0;
        let done = crate::play(&mut app, bot, 40.0, |app| {
            found += crate::STEP;
            left(app) < 6
        });
        assert!(done, "{} are left", left(&mut app));
        println!("two crystals after {found:.1} seconds");
    }

    #[test]
    fn swimmers_look_over_the_water() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let forward: crate::Bot = |world, _| {
            let mut input = world.resource_mut::<Input>();
            input.set_key(KeyCode::KeyW, true);
        };
        let mut lowest = f32::MAX;
        crate::play(&mut app, forward, 4.0, |app| {
            let mut places = app.world.query::<(&Name, &GlobalTransform)>();
            let mut places = places.iter(&app.world);
            let camera = places.find(|(name, _)| name.as_str() == "Camera");
            lowest = lowest.min(camera.unwrap().1 .0.w_axis.y);
            false
        });
        assert!((0.2..0.6).contains(&lowest), "{lowest}");
    }
}
