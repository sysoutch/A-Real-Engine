//! Flies the plane of the flying game through all of its rings and lands it
//! again, with the same keys as a player.

use std::f32::consts::FRAC_PI_2;
use std::path::Path;

use real_engine::prelude::*;
use real_physics::{Dimension, PlaneState};

use super::Robot;
use crate::templates::flying::{RINGS, RINGS_2D, RUNWAY_2D};
use crate::templates::{Camera, Game, Kind, Platform, Recipe};

const SIZE: (u32, u32) = (1280, 720);
/// How often a picture is taken, in frames.
const EVERY: u32 = 110;
/// Where the runway begins, and how fast to come in.
const RUNWAY: Vec3 = Vec3::new(0.0, 0.0, 62.0);
const LANDS_AT: f32 = 17.0;
/// Slow enough for the turns of the course.
const CRUISES_AT: f32 = 28.0;
/// How many steps it looks ahead when it moves the nose.
const AHEAD: f32 = 28.0;
/// It has to be through with it after this many frames.
const LONGEST: u32 = 7000;

/// Someone who flies.
#[derive(Default)]
pub(super) struct Pilot {
    /// How many rings were there at first.
    pub rings: usize,
    pub left: usize,
    pub landed: bool,
    flew: bool,
    /// In half a loop, to turn around in 2D.
    loops: bool,
    /// How steeply it climbed the last time.
    climbed: f32,
}

impl Pilot {
    /// Flies for some steps of the game.
    pub fn fly_on(&mut self, robot: &mut Robot, steps: u32) {
        for _ in 0..steps {
            self.fly(robot);
            robot.workspace().shown().app.tick(1.0 / 60.0);
        }
    }

    /// Holds the keys that bring the plane to the next ring, and then home.
    pub fn fly(&mut self, robot: &mut Robot) {
        let world = &mut robot.workspace().shown().app.world;
        let mut planes = world.query::<(&PlaneState, &GlobalTransform, &Dimension)>();
        let Some((state, place, dimension)) = planes.iter(world).next() else {
            return;
        };
        let (state, matrix) = (*state, place.0);
        let flat = *dimension == Dimension::D2;
        let at = matrix.w_axis.truncate();
        let mut named = world.query::<(&Name, &GlobalTransform)>();
        let mut rings: Vec<Vec3> = named
            .iter(world)
            .filter(|(name, _)| name.as_str() == "Ring")
            .map(|(_, place)| place.0.w_axis.truncate())
            .collect();
        // In the order of the course.
        let course: Vec<Vec3> = match flat {
            true => RINGS_2D.map(|[x, y]| Vec3::new(x, y, 0.0)).into(),
            false => RINGS.map(|([x, y], high, _)| Vec3::new(x, high, -y)).into(),
        };
        rings.sort_by_key(|ring| course.iter().position(|place| place.distance(*ring) < 1.0));
        self.rings = self.rings.max(rings.len());
        self.left = rings.len();
        self.flew |= at.y > 10.0;
        let home = rings.is_empty();
        self.landed = home && self.flew && state.grounded >= 2 && state.speed < 1.0;
        let target = match rings.first() {
            Some(ring) => *ring,
            None if flat && at.x > RUNWAY_2D[1] => Vec3::new(RUNWAY_2D[1] - 8.0, 1.0, 0.0),
            None if flat => Vec3::new(at.x - 30.0, 0.5, 0.0),
            None if at.z > RUNWAY.z + 12.0 => RUNWAY + Vec3::Y * 3.0,
            None => Vec3::new(0.0, 0.5, at.z - 30.0),
        };
        let to = target - at;
        let far = to.with_y(0.0).length().max(1.0);
        let ahead = match flat {
            true => matrix.x_axis.truncate(),
            false => -matrix.z_axis.truncate(),
        };
        let turn = -ahead.cross(to / far).y.atan2(ahead.dot(to / far));
        let lean = (turn * 2.2).clamp(-1.0, 1.0);
        let quick = state.speed > 15.5;
        // In 2D it turns around with half a loop, and lets go then to get upright.
        let points = ahead.x * to.x.signum();
        self.loops = flat
            && state.grounded == 0
            && match self.loops {
                true => points < 0.85,
                false => points < 0.0 && to.x.abs() > 25.0,
            };
        let behind = self.loops;
        let upright = !flat || (state.over > FRAC_PI_2) == (ahead.x < 0.0);
        let quick = quick && (upright || behind);
        let slope = (to.y / far).atan().clamp(-0.45, 0.35);
        let steep = (state.climb / state.speed.max(5.0)).asin();
        // Where it will be soon, or it would swing up and down.
        let climbs = steep + (steep - self.climbed).clamp(-0.02, 0.02) * AHEAD;
        self.climbed = steep;
        let slow = home && far < 220.0;
        let more = behind || state.speed < if slow { LANDS_AT } else { CRUISES_AT };
        for (key, on) in [
            (KeyCode::KeyW, more && (state.grounded == 0 || !home)),
            (KeyCode::KeyS, !more || home && state.grounded > 0),
            (KeyCode::ArrowUp, quick && (behind || climbs < slope - 0.04)),
            (
                KeyCode::ArrowDown,
                quick && !behind && climbs > slope + 0.06,
            ),
            (
                KeyCode::KeyD,
                !flat && state.grounded == 0 && state.bank < lean - 0.08,
            ),
            (
                KeyCode::KeyA,
                !flat && state.grounded == 0 && state.bank > lean + 0.08,
            ),
        ] {
            robot.key(key, on);
        }
    }
}

/// Every plane from behind and from its seat, in both styles.
fn hangar(robot: &mut Robot, folder: &Path, made: &Path) -> Result<(), String> {
    for (style, name) in [
        (ArtStyle::Stylized, "stylized"),
        (ArtStyle::LowPoly, "low-poly"),
    ] {
        let mut recipe = Recipe::new(name, Kind::ThreeD, Game::Flying);
        recipe.camera = Some(Camera::Both);
        recipe.platforms = vec![Platform::Desktop];
        recipe.settle();
        robot.editor.create(&made.join(name), &recipe);
        robot.wait(3);
        robot.workspace().start();
        robot.wait(30);
        let world = &mut robot.workspace().shown().app.world;
        world.insert_resource(style);
        for plane in 0..4 {
            for view in ["behind", "eyes"] {
                robot.wait(60);
                let file = format!("plane-{name}-{plane}-{view}.jpg");
                robot.save_game(&folder.join(file), SIZE, true)?;
                robot.hold(&[KeyCode::KeyV], 4);
                robot.wait(4);
            }
            robot.hold(&[KeyCode::KeyC], 4);
        }
        robot.workspace().stop();
        robot.wait(1);
    }
    Ok(())
}

pub fn tour(robot: &mut Robot, folder: &Path) -> Result<(), String> {
    let made = folder.join(format!("projects-{}", std::process::id()));
    for (name, kind, camera) in [
        ("3d", Kind::ThreeD, Some(Camera::Both)),
        ("eyes", Kind::ThreeD, Some(Camera::FirstPerson)),
        ("2d", Kind::TwoD, None),
    ] {
        let mut recipe = Recipe::new(name, kind, Game::Flying);
        recipe.camera = camera;
        recipe.platforms = vec![Platform::Desktop];
        recipe.settle();
        robot.editor.create(&made.join(name), &recipe);
        robot.wait(3);
        robot.workspace().start();
        robot.wait(30);
        robot.game_size(SIZE);
        let mut pilot = Pilot::default();
        let mut frame = 0;
        while !pilot.landed && frame < LONGEST {
            // In 2D it only shows the way out.
            if kind == Kind::TwoD && frame > 5000 || name == "eyes" && frame > 1000 {
                break;
            }
            if frame % EVERY == 0 {
                robot.game_size(SIZE);
                let file = format!("{name}-{frame:04}.jpg");
                robot.save_game(&folder.join(file), SIZE, true)?;
            }
            pilot.fly_on(robot, 1);
            frame += 1;
        }
        println!(
            "{name}: {} of {} rings, landed: {}, {frame} frames",
            pilot.rings - pilot.left,
            pilot.rings,
            pilot.landed
        );
        robot.save_game(&folder.join(format!("{name}-end.jpg")), SIZE, true)?;
        robot.workspace().stop();
        robot.wait(1);
    }
    hangar(robot, folder, &made)?;
    std::fs::remove_dir_all(&made).map_err(|error| error.to_string())
}
