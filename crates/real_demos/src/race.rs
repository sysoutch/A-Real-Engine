//! The project in `games/race`: a race of cars that are sprites with pictures from all
//! around, or the models that those were taken from.
//! Its files are built into the program, so it also runs in a browser. The editor makes
//! them (`games/tools/race/build.py`), and so is the list of them here.

use real_engine::prelude::*;
use real_paths::Pathway;
use real_physics::Velocity;

macro_rules! project {
    ($($name:literal),* $(,)?) => {
        &[$(($name, include_bytes!(concat!("../../../games/race/", $name)).as_slice())),*]
    };
}

const FILES: &[(&str, &[u8])] = project![
    "game.input.ron",
    "images/Bush 2.png",
    "images/Bush 2_normal.png",
    "images/Bush 2_pixel.png",
    "images/Bush 2_pixel_normal.png",
    "images/Bush.png",
    "images/Bush_normal.png",
    "images/Bush_pixel.png",
    "images/Bush_pixel_normal.png",
    "images/Drum.png",
    "images/Drum_normal.png",
    "images/Drum_pixel.png",
    "images/Drum_pixel_normal.png",
    "images/Fan 2.png",
    "images/Fan 2_normal.png",
    "images/Fan 2_pixel.png",
    "images/Fan 2_pixel_normal.png",
    "images/Fan 3.png",
    "images/Fan 3_normal.png",
    "images/Fan 3_pixel.png",
    "images/Fan 3_pixel_normal.png",
    "images/Fan 4.png",
    "images/Fan 4_normal.png",
    "images/Fan 4_pixel.png",
    "images/Fan 4_pixel_normal.png",
    "images/Fan 5.png",
    "images/Fan 5_normal.png",
    "images/Fan 5_pixel.png",
    "images/Fan 5_pixel_normal.png",
    "images/Fan 6.png",
    "images/Fan 6_normal.png",
    "images/Fan 6_pixel.png",
    "images/Fan 6_pixel_normal.png",
    "images/Fan.png",
    "images/Fan_normal.png",
    "images/Fan_pixel.png",
    "images/Fan_pixel_normal.png",
    "images/Fir 2.png",
    "images/Fir 2_normal.png",
    "images/Fir 2_pixel.png",
    "images/Fir 2_pixel_normal.png",
    "images/Fir 3.png",
    "images/Fir 3_normal.png",
    "images/Fir 3_pixel.png",
    "images/Fir 3_pixel_normal.png",
    "images/Fir 4.png",
    "images/Fir 4_normal.png",
    "images/Fir 4_pixel.png",
    "images/Fir 4_pixel_normal.png",
    "images/Fir.png",
    "images/Fir_normal.png",
    "images/Fir_pixel.png",
    "images/Fir_pixel_normal.png",
    "images/Parked car 2.png",
    "images/Parked car 2_normal.png",
    "images/Parked car 2_pixel.png",
    "images/Parked car 2_pixel_normal.png",
    "images/Parked car 3.png",
    "images/Parked car 3_normal.png",
    "images/Parked car 3_pixel.png",
    "images/Parked car 3_pixel_normal.png",
    "images/Parked car.png",
    "images/Parked car_normal.png",
    "images/Parked car_pixel.png",
    "images/Parked car_pixel_normal.png",
    "images/Player.png",
    "images/Player_normal.png",
    "images/Player_pixel.png",
    "images/Player_pixel_normal.png",
    "images/Post.png",
    "images/Post_normal.png",
    "images/Post_pixel.png",
    "images/Post_pixel_normal.png",
    "images/Rival 2.png",
    "images/Rival 2_normal.png",
    "images/Rival 2_pixel.png",
    "images/Rival 2_pixel_normal.png",
    "images/Rival 3.png",
    "images/Rival 3_normal.png",
    "images/Rival 3_pixel.png",
    "images/Rival 3_pixel_normal.png",
    "images/Rival 4.png",
    "images/Rival 4_normal.png",
    "images/Rival 4_pixel.png",
    "images/Rival 4_pixel_normal.png",
    "images/Rival.png",
    "images/Rival_normal.png",
    "images/Rival_pixel.png",
    "images/Rival_pixel_normal.png",
    "images/Rock 2.png",
    "images/Rock 2_normal.png",
    "images/Rock 2_pixel.png",
    "images/Rock 2_pixel_normal.png",
    "images/Rock 3.png",
    "images/Rock 3_normal.png",
    "images/Rock 3_pixel.png",
    "images/Rock 3_pixel_normal.png",
    "images/Rock 4.png",
    "images/Rock 4_normal.png",
    "images/Rock 4_pixel.png",
    "images/Rock 4_pixel_normal.png",
    "images/Rock 5.png",
    "images/Rock 5_normal.png",
    "images/Rock 5_pixel.png",
    "images/Rock 5_pixel_normal.png",
    "images/Rock 6.png",
    "images/Rock 6_normal.png",
    "images/Rock 6_pixel.png",
    "images/Rock 6_pixel_normal.png",
    "images/Rock.png",
    "images/Rock_normal.png",
    "images/Rock_pixel.png",
    "images/Rock_pixel_normal.png",
    "images/Tree 2.png",
    "images/Tree 2_normal.png",
    "images/Tree 2_pixel.png",
    "images/Tree 2_pixel_normal.png",
    "images/Tree.png",
    "images/Tree_normal.png",
    "images/Tree_pixel.png",
    "images/Tree_pixel_normal.png",
    "materials/band.material.ron",
    "materials/crate.material.ron",
    "materials/dark.material.ron",
    "materials/hill.material.ron",
    "materials/lake.material.ron",
    "materials/land.material.ron",
    "materials/meadow.material.ron",
    "materials/sand.material.ron",
    "materials/target.material.ron",
    "materials/white.material.ron",
    "project.ron",
    "scenes/main.scene.ron",
    "scripts/buttons.lua",
    "scripts/chase.lua",
    "scripts/garage.lua",
    "scripts/kart.lua",
    "scripts/looks.lua",
    "scripts/pause.lua",
    "scripts/race.lua",
    "scripts/rival.lua",
    "scripts/seat.lua",
    "scripts/switch_view.lua",
    "scripts/touch.lua",
    "sounds/music.ogg",
    "sprites/Bush 2 3D.prefab.ron",
    "sprites/Bush 2.prefab.ron",
    "sprites/Bush 2.sprite.ron",
    "sprites/Bush 3D.prefab.ron",
    "sprites/Bush.prefab.ron",
    "sprites/Bush.sprite.ron",
    "sprites/Drum 3D.prefab.ron",
    "sprites/Drum.prefab.ron",
    "sprites/Drum.sprite.ron",
    "sprites/Fan 2 3D.prefab.ron",
    "sprites/Fan 2.prefab.ron",
    "sprites/Fan 2.sprite.ron",
    "sprites/Fan 3 3D.prefab.ron",
    "sprites/Fan 3.prefab.ron",
    "sprites/Fan 3.sprite.ron",
    "sprites/Fan 3D.prefab.ron",
    "sprites/Fan 4 3D.prefab.ron",
    "sprites/Fan 4.prefab.ron",
    "sprites/Fan 4.sprite.ron",
    "sprites/Fan 5 3D.prefab.ron",
    "sprites/Fan 5.prefab.ron",
    "sprites/Fan 5.sprite.ron",
    "sprites/Fan 6 3D.prefab.ron",
    "sprites/Fan 6.prefab.ron",
    "sprites/Fan 6.sprite.ron",
    "sprites/Fan.prefab.ron",
    "sprites/Fan.sprite.ron",
    "sprites/Fir 2 3D.prefab.ron",
    "sprites/Fir 2.prefab.ron",
    "sprites/Fir 2.sprite.ron",
    "sprites/Fir 3 3D.prefab.ron",
    "sprites/Fir 3.prefab.ron",
    "sprites/Fir 3.sprite.ron",
    "sprites/Fir 3D.prefab.ron",
    "sprites/Fir 4 3D.prefab.ron",
    "sprites/Fir 4.prefab.ron",
    "sprites/Fir 4.sprite.ron",
    "sprites/Fir.prefab.ron",
    "sprites/Fir.sprite.ron",
    "sprites/Parked car 2 3D.prefab.ron",
    "sprites/Parked car 2.prefab.ron",
    "sprites/Parked car 2.sprite.ron",
    "sprites/Parked car 3 3D.prefab.ron",
    "sprites/Parked car 3.prefab.ron",
    "sprites/Parked car 3.sprite.ron",
    "sprites/Parked car 3D.prefab.ron",
    "sprites/Parked car.prefab.ron",
    "sprites/Parked car.sprite.ron",
    "sprites/Player 3D.prefab.ron",
    "sprites/Player.prefab.ron",
    "sprites/Player.sprite.ron",
    "sprites/Post 3D.prefab.ron",
    "sprites/Post.prefab.ron",
    "sprites/Post.sprite.ron",
    "sprites/Rival 2 3D.prefab.ron",
    "sprites/Rival 2.prefab.ron",
    "sprites/Rival 2.sprite.ron",
    "sprites/Rival 3 3D.prefab.ron",
    "sprites/Rival 3.prefab.ron",
    "sprites/Rival 3.sprite.ron",
    "sprites/Rival 3D.prefab.ron",
    "sprites/Rival 4 3D.prefab.ron",
    "sprites/Rival 4.prefab.ron",
    "sprites/Rival 4.sprite.ron",
    "sprites/Rival.prefab.ron",
    "sprites/Rival.sprite.ron",
    "sprites/Rock 2 3D.prefab.ron",
    "sprites/Rock 2.prefab.ron",
    "sprites/Rock 2.sprite.ron",
    "sprites/Rock 3 3D.prefab.ron",
    "sprites/Rock 3.prefab.ron",
    "sprites/Rock 3.sprite.ron",
    "sprites/Rock 3D.prefab.ron",
    "sprites/Rock 4 3D.prefab.ron",
    "sprites/Rock 4.prefab.ron",
    "sprites/Rock 4.sprite.ron",
    "sprites/Rock 5 3D.prefab.ron",
    "sprites/Rock 5.prefab.ron",
    "sprites/Rock 5.sprite.ron",
    "sprites/Rock 6 3D.prefab.ron",
    "sprites/Rock 6.prefab.ron",
    "sprites/Rock 6.sprite.ron",
    "sprites/Rock.prefab.ron",
    "sprites/Rock.sprite.ron",
    "sprites/Tree 2 3D.prefab.ron",
    "sprites/Tree 2.prefab.ron",
    "sprites/Tree 2.sprite.ron",
    "sprites/Tree 3D.prefab.ron",
    "sprites/Tree.prefab.ron",
    "sprites/Tree.sprite.ron",
    "terrain/racetrack.terrain",
];

pub fn game(app: &mut App) {
    let files = FILES
        .iter()
        .map(|(name, bytes)| (name.to_string(), bytes.to_vec()));
    real_runtime::add_files(app, files.collect()).expect("the project is complete");
}

/// Meters between two places that the bot drives to.
const APART: f32 = 1.0;
/// How far ahead it looks.
const AHEAD: usize = 12;
/// Meters per second in sharp bends.
const SLOW: f32 = 9.0;

/// Drives along the road, changes the look twice, and makes a pause.
pub fn bot(world: &mut World, time: f32) {
    let pressed = |at: f32| (at..at + 0.1).contains(&time);
    {
        let mut input = world.resource_mut::<Input>();
        input.set_key(
            KeyCode::KeyL,
            pressed(12.0) || pressed(18.0) || pressed(24.0),
        );
        input.set_key(KeyCode::KeyP, pressed(30.0) || pressed(31.5));
    }
    drive(world);
}

fn drive(world: &mut World) {
    let mut cars = world.query::<(&Name, &GlobalTransform, &Velocity)>();
    let car = (cars.iter(world)).find(|(name, ..)| name.as_str() == "Player");
    let Some((car, speed)) = car.map(|(_, place, moves)| (place.0, moves.linear.length())) else {
        return;
    };
    let mut roads = world.query::<(&Pathway, &GlobalTransform)>();
    let Some((road, place)) = roads.iter(world).find(|(road, _)| road.closed) else {
        return;
    };
    let line = road.along(APART).into_iter();
    let line: Vec<Vec3> = line.map(|(at, _)| place.0.transform_point3(at)).collect();
    let at = car.w_axis.truncate();
    let away = |place: &Vec3| ((*place - at) * Vec3::new(1.0, 0.0, 1.0)).length_squared();
    let nearest = (0..line.len()).min_by(|a, b| away(&line[*a]).total_cmp(&away(&line[*b])));
    let Some(nearest) = nearest else {
        return;
    };
    let ahead = |far: usize| line[(nearest + far) % line.len()];
    // As the car sees it: to its right, and in front of it.
    let to = car.inverse().transform_point3(ahead(AHEAD));
    let steer = to.x.atan2(-to.z);
    let (now, then) = (ahead(4) - ahead(2), ahead(22) - ahead(20));
    let bend = now.angle_between(then);
    let mut input = world.resource_mut::<Input>();
    input.set_pad_axis(GamepadAxis::LeftStickX, (steer * 2.4).clamp(-1.0, 1.0));
    // Lets go of the gas in bends, but never stands still.
    input.set_key(KeyCode::KeyW, bend < 0.5 || speed < SLOW);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// From the road into the pond, where it is shallow and where it is deep.
    #[test]
    fn the_lake_gives_cars_back_where_they_left_the_road() {
        const SHALLOW: Vec3 = Vec3::new(-5.0, -1.3, -3.0);
        const DEEP: Vec3 = Vec3::new(-7.0, -1.9, -4.0);
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let run = |app: &mut App, seconds: f32| {
            (0..(seconds / crate::STEP) as u32).for_each(|_| app.tick(crate::STEP));
        };
        let player = |app: &mut App, to: Option<Vec3>| {
            let mut cars = app.world.query::<(&Name, &mut Transform)>();
            let mut cars = cars.iter_mut(&mut app.world);
            let (_, mut car) = (cars.find(|(name, _)| name.as_str() == "Player")).unwrap();
            car.translation = to.unwrap_or(car.translation);
            car.translation
        };
        // After the lights, on two sides of the pond.
        run(&mut app, 4.0);
        for road in [Vec3::new(-22.0, 0.8, 0.0), Vec3::new(1.0, 0.8, 6.0)] {
            for water in [SHALLOW, DEEP] {
                player(&mut app, Some(road));
                run(&mut app, 0.5);
                player(&mut app, Some(water));
                // Held there, as a car on the slope of the shore stands.
                for _ in 0..120 {
                    if player(&mut app, None).distance(water) < 2.0 {
                        player(&mut app, Some(water));
                    }
                    app.tick(crate::STEP);
                }
                let back = player(&mut app, None);
                let away = (back - road).length();
                assert!(away < 6.0, "from {water} to {back}, not {road}");
            }
        }
    }

    /// Its nose then hangs on the far shore, and only its tail is under water.
    #[test]
    fn who_drives_into_the_lake_is_back_on_the_road() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let (mut left, mut wet) = (Vec3::ZERO, false);
        for frame in 0..(9.0 / crate::STEP) as u32 {
            let mut cars = app.world.query::<(&Name, &GlobalTransform, &Velocity)>();
            let car = (cars.iter(&app.world)).find(|(name, ..)| name.as_str() == "Player");
            let car = car.expect("there is a player").1 .0;
            let place = car.w_axis.truncate();
            wet |= place.y < -0.9;
            // After the lights, across the grass.
            if frame as f32 * crate::STEP < 4.0 {
                left = place;
            }
            let to = car.inverse().transform_point3(Vec3::new(-5.0, 0.0, -2.0));
            let steer = if wet { 0.0 } else { to.x.atan2(-to.z) * 2.0 };
            let mut input = app.world.resource_mut::<Input>();
            input.set_pad_axis(GamepadAxis::LeftStickX, steer.clamp(-1.0, 1.0));
            input.set_key(KeyCode::KeyW, frame > 0 && !wet);
            app.tick(crate::STEP);
            if frame as f32 * crate::STEP > 8.5 {
                let away = (place - left).length();
                assert!(wet && away < 8.0, "it left at {left} and is at {place}");
            }
        }
    }

    #[test]
    fn the_race_can_be_driven_to_its_end() {
        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        game(&mut app);
        let done = crate::play(
            &mut app,
            |world, time| {
                drive(world);
                // Into the pond once, where the way of the car must not get lost.
                if (20.0..20.0 + crate::STEP).contains(&time) {
                    let mut cars = world.query::<(&Name, &mut Transform)>();
                    let car = (cars.iter_mut(world)).find(|(name, _)| name.as_str() == "Player");
                    car.expect("there is a player").1.translation = Vec3::new(-7.0, -1.9, -4.0);
                }
            },
            200.0,
            |app| {
                let mut elements = app.world.query::<(&Name, &real_ui::UiElement)>();
                let mut elements = elements.iter(&app.world);
                elements.any(|(name, element)| name.as_str() == "Result" && element.visible)
            },
        );
        assert!(done, "nobody came to the end");
    }
}
