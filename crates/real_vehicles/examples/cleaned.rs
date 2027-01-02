//! Shows that vehicles look the same once what nobody can see is taken out:
//! takes pictures before and after from many sides, and compares them.
//!
//! `cargo run -p real_vehicles --example cleaned -- <folder>` saves both next to
//! each other for each vehicle, from where they differ the most, and on the right
//! where that is.

use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_vehicles::{Airplane, AirplaneKind, Car, CarKind, Garage, Ship};

const SIZE: [u32; 2] = [480, 360];
/// Smaller differences of a color are only rounding.
const SEEN: u8 = 10;

enum Vehicle {
    Car(Car),
    Ship(Ship),
    Airplane(Airplane),
}

fn main() {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "cleaned".into());
    std::fs::create_dir_all(&folder).expect("a folder for the pictures");
    let mut renderer =
        pollster::block_on(Renderer::headless(true)).expect("a graphics card to draw with");
    for (name, vehicle, size) in vehicles() {
        let mut app = App::new();
        app.add_plugin(real_vehicles::plugin);
        let sun = Transform::default().looking_at(Vec3::new(0.55, -0.75, 0.5), Vec3::Y);
        app.world.spawn((DirectionalLight::default(), sun));
        // Simpler meshes for the distance are made while pictures are taken,
        // which would be a difference of its own.
        app.world.insert_resource(Culling {
            steps: false,
            ..Culling::default()
        });
        let camera = app
            .world
            .spawn((Camera::perspective(), Transform::default()))
            .id();
        match vehicle {
            Vehicle::Car(car) => app.world.spawn(car),
            Vehicle::Ship(ship) => app.world.spawn(ship),
            Vehicle::Airplane(plane) => app.world.spawn(plane),
        };
        app.world.flush();
        let before = pictures(&mut renderer, &mut app, camera, size);
        let triangles = count(&mut app.world);
        while app.world.resource::<Garage>().is_cleaning() {
            app.tick(0.0);
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        let after = pictures(&mut renderer, &mut app, camera, size);
        let left = count(&mut app.world);
        let differ = |view: usize| {
            let (old, new) = (&before[view].rgba, &after[view].rgba);
            let pixels = old.as_chunks::<4>().0.iter().zip(new.as_chunks::<4>().0);
            pixels
                .filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > SEEN))
                .count()
        };
        let counts: Vec<usize> = (0..before.len()).map(differ).collect();
        let worst = (0..counts.len())
            .max_by_key(|view| counts[*view])
            .unwrap_or(0);
        println!(
            "{name}: {} to {} triangles, low poly {} to {}. Pixels that differ in {} pictures: {}, at most {} (view {worst})",
            triangles[0], left[0], triangles[1], left[1],
            counts.len(), counts.iter().sum::<usize>(), counts[worst],
        );
        let mut both = image::RgbaImage::new(SIZE[0] * 3, SIZE[1]);
        for (index, picture) in [&before[worst], &after[worst]].into_iter().enumerate() {
            let picture = image::RgbaImage::from_raw(SIZE[0], SIZE[1], picture.rgba.clone());
            let picture = picture.expect("a whole picture");
            image::imageops::replace(&mut both, &picture, index as i64 * SIZE[0] as i64, 0);
        }
        // What differs, much brighter, on the right.
        for y in 0..SIZE[1] {
            for x in 0..SIZE[0] {
                let [a, b] = [0, SIZE[0]].map(|from| both.get_pixel(from + x, y).0);
                let away = [0, 1, 2].map(|i| a[i].abs_diff(b[i]).saturating_mul(8));
                let pixel = image::Rgba([away[0], away[1], away[2], 255]);
                both.put_pixel(SIZE[0] * 2 + x, y, pixel);
            }
        }
        let path = format!("{folder}/{name}.png");
        both.save(path).expect("a place for the pictures");
    }
}

fn vehicles() -> Vec<(String, Vehicle, f32)> {
    let mut all = Vec::new();
    for (index, kind) in CarKind::ALL.into_iter().enumerate() {
        for (extra, seed) in [(false, 1), (true, 4 + index as u32)] {
            let usual = Car::of(kind);
            let car = Car {
                seed,
                spoiler: extra || usual.spoiler,
                rack: extra || usual.rack,
                ..usual
            };
            let name = format!("{kind:?} {seed}").to_lowercase();
            all.push((name, Vehicle::Car(car), car.length));
        }
    }
    for (length, masts, sails) in [(8.0, 1, 1.0), (18.0, 3, 1.0), (34.0, 2, 0.3)] {
        let ship = Ship {
            length,
            masts,
            sails,
            width: length * 0.3,
            rocking: 0.0,
            ..Ship::default()
        };
        all.push((format!("ship {length}"), Vehicle::Ship(ship), length));
    }
    for kind in AirplaneKind::ALL {
        let plane = Airplane::of(kind);
        let name = format!("{kind:?}").to_lowercase();
        all.push((name, Vehicle::Airplane(plane), plane.length));
    }
    all
}

/// Around it at three heights, from above and below, close, and in both looks.
fn pictures(renderer: &mut Renderer, app: &mut App, camera: Entity, size: f32) -> Vec<Image> {
    let mut all = Vec::new();
    for style in [ArtStyle::Stylized, ArtStyle::LowPoly] {
        app.world.insert_resource(style);
        for (height, away) in [
            (0.06, 1.0),
            (0.5, 0.9),
            (1.1, 0.7),
            (-0.6, 0.8),
            (0.25, 0.55),
        ] {
            for side in 0..8 {
                let turn = (side as f32 + 0.3) * std::f32::consts::TAU / 8.0;
                let (sin, cos) = turn.sin_cos();
                let from = Vec3::new(sin * away, height, cos * away) * size;
                let place = Transform::from_translation(from);
                let place = place.looking_at(Vec3::Y * size * 0.12, Vec3::Y);
                app.world.entity_mut(camera).insert(place);
                app.update_transforms();
                all.push(
                    renderer
                        .capture(&mut app.world, SIZE[0], SIZE[1])
                        .expect("a picture"),
                );
            }
        }
    }
    all
}

/// Triangles of the usual and of the low-poly look.
fn count(world: &mut World) -> [usize; 2] {
    let mut shown = world.query::<(&MeshRenderer, &LowPoly)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let size = |mesh| {
        meshes
            .get(mesh)
            .map_or(0, |mesh: &Mesh| mesh.indices.len() / 3)
    };
    shown.iter(world).fold([0, 0], |sum, (full, low)| {
        [sum[0] + size(full.mesh), sum[1] + size(low.mesh)]
    })
}
