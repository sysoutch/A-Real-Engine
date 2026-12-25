//! Trees and bushes that grow from a few numbers, next to each other:
//! `cargo run -p real_demos --example plants`. Drag to look around, and use
//! the wheel to get closer.

use real_demos::launch;
use real_engine::prelude::*;
use real_plants::Plant;

#[derive(Component)]
struct Orbit {
    turn: f32,
    tilt: f32,
    distance: f32,
    middle: Vec3,
    last: Vec2,
}

/// A meadow in front of a wood stands this far to the side.
const GARDEN: f32 = 400.0;

/// Where the pictures are taken: turn, tilt, distance and what they look at.
const VIEWS: [(&str, f32, f32, f32, Vec3); 7] = [
    ("all", 0.0, 0.30, 25.0, Vec3::new(0.0, 1.5, 0.0)),
    ("firs", 0.10, 0.10, 13.0, Vec3::new(0.0, 2.4, -14.0)),
    ("leafy", -0.1, 0.16, 11.0, Vec3::new(4.0, 2.0, 0.5)),
    ("bushes", 0.1, 0.30, 7.0, Vec3::new(0.0, 0.4, 5.0)),
    ("feet", 0.3, 0.12, 3.6, Vec3::new(1.2, 0.8, 0.5)),
    ("far", 0.0, 0.14, 60.0, Vec3::new(0.0, 1.5, 0.0)),
    ("garden", 0.12, 0.09, 15.0, Vec3::new(GARDEN, 2.1, 0.0)),
];

fn main() {
    let pictures = VIEWS.iter().enumerate();
    let pictures: Vec<_> = pictures
        .map(|(index, view)| (index as f32 * 0.2 + 0.15, view.0))
        .collect();
    launch("A Real Engine: plants", game, bot, &pictures);
}

fn bot(world: &mut World, time: f32) {
    let view = VIEWS[((time / 0.2) as usize).min(VIEWS.len() - 1)];
    let mut orbits = world.query::<&mut Orbit>();
    for mut orbit in orbits.iter_mut(world) {
        (_, orbit.turn, orbit.tilt, orbit.distance, orbit.middle) = view;
    }
}

fn game(app: &mut App) {
    app.add_plugin(real_runtime::plugin);
    let world = &mut app.world;
    let mut row = |z: f32, wide: f32, plants: Vec<Plant>| {
        let count = plants.len() as f32;
        for (index, plant) in plants.into_iter().enumerate() {
            let x = (index as f32 - (count - 1.0) * 0.5) * wide;
            world.spawn((plant, Transform::from_xyz(x, 0.0, z)));
        }
    };
    let gold = Vec3::new(0.85, 0.27, 0.02);
    let pink = Vec3::new(0.86, 0.36, 0.46);
    let (fir, leafy, bush) = (Plant::fir(), Plant::leafy(), Plant::bush());
    let seed = |plant: Plant, seed: u32| Plant { seed, ..plant };
    row(
        -14.0,
        3.2,
        vec![
            fir,
            seed(fir, 2),
            Plant {
                height: 5.6,
                width: 2.2,
                bare: 0.10,
                ..seed(fir, 3)
            },
            Plant {
                height: 3.0,
                width: 2.0,
                ..seed(fir, 4)
            },
            Plant {
                snow: 0.7,
                ..seed(fir, 5)
            },
            Plant {
                snow: 1.0,
                height: 5.2,
                ..seed(fir, 6)
            },
        ],
    );
    row(
        0.5,
        3.7,
        vec![
            leafy,
            seed(leafy, 2),
            Plant {
                height: 4.8,
                width: 3.0,
                bare: 0.42,
                ..seed(leafy, 3)
            },
            Plant {
                leaf_color: gold,
                ..seed(leafy, 4)
            },
            Plant {
                leaf_color: pink,
                blossoms: 0.6,
                lean: 0.12,
                ..seed(leafy, 5)
            },
        ],
    );
    row(
        5.0,
        2.4,
        vec![
            bush,
            seed(bush, 2),
            Plant {
                blossoms: 1.0,
                blossom_color: Vec3::new(0.9, 0.85, 0.8),
                ..seed(bush, 3)
            },
            Plant {
                height: 1.5,
                width: 1.6,
                blossoms: 0.0,
                ..seed(bush, 4)
            },
            Plant {
                snow: 0.8,
                blossoms: 0.0,
                ..seed(bush, 5)
            },
        ],
    );
    let mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::plane(200.0, 1));
    let ground = Material::lit(srgb(0.42, 0.60, 0.26)).metallic_roughness(0.0, 1.0);
    let material = world.resource_mut::<Assets<Material>>().add(ground);
    world.spawn(MeshRenderer { mesh, material });
    // Bushes give way to a ball that lies in one.
    let mesh = world.resource_mut::<Assets<Mesh>>().add(Mesh::sphere(0.4));
    let red = Material::lit(srgb(0.9, 0.15, 0.12)).metallic_roughness(0.0, 0.35);
    let material = world.resource_mut::<Assets<Material>>().add(red);
    let ball = MeshRenderer { mesh, material };
    let place = Transform::from_xyz(-2.1, 0.4, 5.75);
    world.spawn((ball, place, Presence { radius: 0.4 }));
    garden(world);
    let mut environment = world.resource_mut::<Environment>();
    SkyPreset::Fair.change(&mut environment);
    environment.fog_density = 0.0;
    environment.shadow_distance = 40.0;
    world.spawn((
        Camera {
            projection: Projection::Perspective {
                fov_y: 0.7,
                near: 0.1,
                far: 500.0,
            },
            ..Camera::perspective()
        },
        Orbit {
            turn: 0.0,
            tilt: 0.3,
            distance: 22.0,
            middle: Vec3::Y,
            last: Vec2::ZERO,
        },
    ));
    world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(-1.2, 2.0, 1.4).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    app.add_systems(Stage::Update, look_around);
}

fn garden(world: &mut World) {
    let (fir, leafy, bush) = (Plant::fir(), Plant::leafy(), Plant::bush());
    let colored = |seed, height, color: [f32; 3], blossoms| Plant {
        seed,
        height,
        leaf_color: Vec3::from(color),
        blossoms,
        ..leafy
    };
    let gold = [0.85, 0.27, 0.02];
    let pink = [0.86, 0.36, 0.46];
    let green = leafy.leaf_color.to_array();
    let shrub = |seed, blossoms| Plant {
        seed,
        blossoms,
        ..bush
    };
    let mut plants = vec![
        (colored(3, 5.2, green, 0.0), -6.2, -1.0),
        (colored(5, 4.2, pink, 0.6), -1.9, 0.6),
        (colored(4, 4.6, gold, 0.0), 2.6, -1.6),
        (colored(2, 5.4, green, 0.0), 7.2, 0.2),
        (shrub(3, 1.0), -4.1, 3.4),
        (shrub(2, 0.4), 0.7, 3.9),
        (shrub(4, 0.0), 5.0, 3.2),
    ];
    // The wood: a few firs, each used many times.
    for index in 0..60 {
        let (column, row) = (index % 20, index / 20);
        let aside = ((index * 7) % 5) as f32 * 0.5;
        let fir = Plant {
            height: 5.0 + (index % 4) as f32 * 0.8,
            seed: 1 + index % 4,
            ..fir
        };
        let x = (column as f32 - 9.5) * 2.6 + aside;
        plants.push((fir, x, -9.0 - row as f32 * 3.2 - aside));
    }
    for (plant, x, z) in plants {
        world.spawn((plant, Transform::from_xyz(GARDEN + x, 0.0, z)));
    }
    let ground = MeshRenderer {
        mesh: world
            .resource_mut::<Assets<Mesh>>()
            .add(Mesh::plane(160.0, 32)),
        material: world
            .resource_mut::<Assets<Material>>()
            .add(Material::ground()),
    };
    world.spawn((ground, Transform::from_xyz(GARDEN, 0.0, 0.0)));
    let patch = Mesh::grass(10.0, 9000, 0.3, |_, _| Some(0.0));
    let grass = MeshRenderer {
        mesh: world.resource_mut::<Assets<Mesh>>().add(patch),
        material: world
            .resource_mut::<Assets<Material>>()
            .add(Material::grass()),
    };
    for index in 0..20 {
        let (column, row) = ((index % 5) as f32 - 2.0, (index / 5) as f32);
        let place = Vec3::new(GARDEN + column * 10.0, 0.0, 10.0 - row * 10.0);
        world.spawn((grass, Transform::from_translation(place)));
    }
}

fn look_around(input: Res<Input>, mut cameras: Query<(&mut Orbit, &mut Transform)>) {
    for (mut orbit, mut transform) in &mut cameras {
        let moved = (input.cursor - orbit.last) * 0.01;
        orbit.last = input.cursor;
        if input.mouse(MouseButton::Left) {
            orbit.turn -= moved.x;
            orbit.tilt = (orbit.tilt + moved.y).clamp(0.02, 1.5);
        }
        orbit.distance *= 0.9f32.powf(input.scroll.y);
        let turn = Quat::from_euler(EulerRot::YXZ, orbit.turn, -orbit.tilt, 0.0);
        transform.rotation = turn;
        transform.translation = orbit.middle + turn * Vec3::Z * orbit.distance;
    }
}
