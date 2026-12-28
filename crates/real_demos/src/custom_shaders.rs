//! The project in `games/custom_shaders`: a bar that shows what shader files of a
//! project can do. Its files are built into the program, so it also runs in a
//! browser.

use real_engine::prelude::*;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/custom_shaders/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "project.ron",
    "scenes/main.scene.ron",
    "prefabs/bullet_hole.prefab.ron",
    "materials/banner.material.ron",
    "materials/blue.material.ron",
    "materials/brass.material.ron",
    "materials/bullet_hole.material.ron",
    "materials/comic_dots.material.ron",
    "materials/comic_lines.material.ron",
    "materials/floor.material.ron",
    "materials/foil.material.ron",
    "materials/glass.material.ron",
    "materials/hologram.material.ron",
    "materials/liquid.material.ron",
    "materials/orange.material.ron",
    "materials/planet.material.ron",
    "materials/portal.material.ron",
    "materials/rippled_glass.material.ron",
    "materials/shield.material.ron",
    "materials/stage.material.ron",
    "materials/statue.material.ron",
    "materials/wall.material.ron",
    "materials/wood.material.ron",
    "materials/yellow.material.ron",
    "models/chest_low.glb",
    "models/horse.glb",
    "models/person.glb",
    "shaders/banner.wgsl",
    "shaders/bullet_hole.wgsl",
    "shaders/comic.wgsl",
    "shaders/dissolve.wgsl",
    "shaders/foil.wgsl",
    "shaders/force_field.wgsl",
    "shaders/glass.wgsl",
    "shaders/hologram.wgsl",
    "shaders/liquid.wgsl",
    "shaders/planet.wgsl",
    "shaders/portal.wgsl",
    "scripts/buttons.lua",
    "scripts/drink.lua",
    "scripts/game.lua",
    "scripts/shield.lua",
    "scripts/statue.lua",
    "scripts/turn.lua",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Where it clicks, as parts of the window, and when. First the shield and the wall, then
/// it goes to the bar for a few shots at the wall there and a drink from two glasses.
const CLICKS: [(f32, Vec2); 12] = [
    (0.6, Vec2::new(0.79, 0.62)),
    (1.0, Vec2::new(0.50, 0.12)),
    (1.4, Vec2::new(0.38, 0.62)),
    (6.0, Vec2::new(0.56, 0.94)),
    (8.4, Vec2::new(0.42, 0.22)),
    (8.6, Vec2::new(0.50, 0.17)),
    (8.8, Vec2::new(0.58, 0.25)),
    (9.0, Vec2::new(0.66, 0.16)),
    (9.2, Vec2::new(0.49, 0.29)),
    (11.0, Vec2::new(0.28, 0.52)),
    (11.4, Vec2::new(0.28, 0.52)),
    (11.6, Vec2::new(0.55, 0.52)),
];

pub fn bot(world: &mut World, time: f32) {
    let window = world.resource::<WindowState>();
    let size = Vec2::new(window.width as f32, window.height as f32);
    let due = CLICKS
        .iter()
        .find(|(at, _)| (*at..at + 0.05).contains(&time));
    let mut input = world.resource_mut::<real_engine::input::Input>();
    let left = real_engine::input::MouseButton::Left;
    match due {
        Some((_, place)) => {
            input.cursor = *place * size;
            input.set_mouse(left, true);
        }
        None => input.set_mouse(left, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::STEP;

    #[test]
    fn a_click_on_the_wall_leaves_a_hole_and_one_on_a_glass_empties_it() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        for (shader, _) in FILES.iter().filter(|(name, _)| name.ends_with(".wgsl")) {
            let shaders = app.world.resource::<Assets<Shader>>();
            let shader = shaders.find(shader).unwrap();
            assert_eq!(shaders.get(shader).unwrap().problem, None);
        }
        let fill = |app: &mut App| {
            let mut all = app.world.query::<&ShaderValues>();
            let all = all.iter(&app.world);
            let fills = all.filter_map(|values| Some(values.0.get("fill")?.numbers()[0]));
            fills.collect::<Vec<f32>>()
        };
        for frame in 0..(13.0 / STEP) as u32 {
            bot(&mut app.world, frame as f32 * STEP);
            app.tick(STEP);
            if frame == 30 {
                assert!(fill(&mut app).iter().any(|fill| (fill - 0.8).abs() < 0.01));
            }
        }
        let mut names = app.world.query::<&Name>();
        let names = names.iter(&app.world);
        let holes = names.filter(|name| name.as_str() == "Bullet hole").count();
        assert_eq!(holes, 6);
        // Two sips of the first, and one of the third.
        let mut fills = fill(&mut app);
        fills.sort_by(f32::total_cmp);
        for (fill, expected) in fills.iter().zip([0.15, 0.4, 0.55]) {
            assert!((fill - expected).abs() < 0.02, "{fills:?}");
        }
    }
}
