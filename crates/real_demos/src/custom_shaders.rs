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
    "materials/floor.material.ron",
    "materials/glass.material.ron",
    "materials/liquid.material.ron",
    "materials/orange.material.ron",
    "materials/rippled_glass.material.ron",
    "materials/wall.material.ron",
    "materials/wood.material.ron",
    "materials/yellow.material.ron",
    "shaders/banner.wgsl",
    "shaders/bullet_hole.wgsl",
    "shaders/glass.wgsl",
    "shaders/liquid.wgsl",
    "scripts/drink.lua",
    "scripts/game.lua",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Where it clicks, as parts of the window, and when. First a few shots at the
/// wall, then a drink from two glasses.
const CLICKS: [(f32, Vec2); 8] = [
    (0.4, Vec2::new(0.42, 0.22)),
    (0.6, Vec2::new(0.50, 0.17)),
    (0.8, Vec2::new(0.58, 0.25)),
    (1.0, Vec2::new(0.66, 0.16)),
    (1.2, Vec2::new(0.49, 0.29)),
    (3.0, Vec2::new(0.28, 0.52)),
    (3.4, Vec2::new(0.28, 0.52)),
    (3.6, Vec2::new(0.55, 0.52)),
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
        for shader in ["banner", "bullet_hole", "glass", "liquid"] {
            let shaders = app.world.resource::<Assets<Shader>>();
            let shader = shaders.find(&format!("shaders/{shader}.wgsl")).unwrap();
            assert_eq!(shaders.get(shader).unwrap().problem, None);
        }
        let fill = |app: &mut App| {
            let mut all = app.world.query::<&ShaderValues>();
            let all = all.iter(&app.world);
            let fills = all.filter_map(|values| Some(values.0.get("fill")?.numbers()[0]));
            fills.collect::<Vec<f32>>()
        };
        for frame in 0..(5.0 / STEP) as u32 {
            bot(&mut app.world, frame as f32 * STEP);
            app.tick(STEP);
            if frame == 30 {
                assert!(fill(&mut app).iter().any(|fill| (fill - 0.8).abs() < 0.01));
            }
        }
        let mut names = app.world.query::<&Name>();
        let names = names.iter(&app.world);
        let holes = names.filter(|name| name.as_str() == "Bullet hole").count();
        assert_eq!(holes, 5);
        // Two sips of the first, and one of the third.
        let mut fills = fill(&mut app);
        fills.sort_by(f32::total_cmp);
        for (fill, expected) in fills.iter().zip([0.15, 0.4, 0.55]) {
            assert!((fill - expected).abs() < 0.02, "{fills:?}");
        }
    }
}
