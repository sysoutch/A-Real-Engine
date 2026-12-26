//! Someone swims, climbs a wall and a ladder, and rides a horse, and horses show all
//! that they can.
//!
//! `cargo run -p real_runtime --example moves -- --shot <folder>` saves pictures of it.

use real_animation::{AnimationPlayer, AnimationStates};
use real_engine::prelude::*;
use real_physics::{CharacterController, Collider, Velocity};
use real_props::{Figure, FigureKind};
use real_runtime::{ride, Climbable, Climbing, Limbs, Mount, Swimming};

/// Walks this way all the time, as a script would let it.
#[derive(Component)]
struct Walks(Vec3);

#[derive(Component)]
struct Rider;

#[derive(Component)]
struct Horse;

const STATES: &str = r#"(
    states: [
        (name: "Idle"),
        (name: "Move", clips: [(clip: "Walk", at: 1.5), (clip: "Run", at: 6)]),
        (name: "Float"), (name: "Swim"), (name: "Climb"), (name: "Ride"),
    ],
    transitions: [
        (from: "", to: "Ride", when: [(value: "riding", is: Above(0.5))]),
        (from: "", to: "Climb", when: [(value: "climbing", is: Above(0.5))]),
        (from: "", to: "Swim", when: [(value: "swimming", is: Above(0.5)), (value: "speed", is: Above(0.4))], fade: 0.4),
        (from: "", to: "Float", when: [(value: "swimming", is: Above(0.5)), (value: "speed", is: Below(0.4))], fade: 0.4),
        (from: "Idle", to: "Move", when: [(value: "speed", is: Above(0.3))]),
        (from: "Move", to: "Idle", when: [(value: "speed", is: Below(0.3))]),
        (from: "Swim", to: "Move", when: [(value: "swimming", is: Below(0.5))]),
        (from: "Float", to: "Move", when: [(value: "swimming", is: Below(0.5))]),
        (from: "Climb", to: "Move", when: [(value: "climbing", is: Below(0.5))]),
    ],
)"#;

const GAITS: &str = r#"(
    states: [
        (name: "Idle"),
        (name: "Move", clips: [(clip: "Walk", at: 1.3), (clip: "Trot", at: 4), (clip: "Gallop", at: 9)]),
    ],
    transitions: [
        (from: "Idle", to: "Move", when: [(value: "speed", is: Above(0.2))]),
        (from: "Move", to: "Idle", when: [(value: "speed", is: Below(0.2))]),
    ],
)"#;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((Camera::perspective(), Transform::default()));
    commands.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(-0.5, -0.8, -0.6), Vec3::Y),
    ));
    let cube = meshes.add(Mesh::cuboid(Vec3::ONE));
    let stone = materials.add(Material::lit(srgb(0.60, 0.58, 0.52)));
    let wood = materials.add(Material::lit(srgb(0.50, 0.32, 0.16)));
    let grass = materials.add(Material::lit(srgb(0.30, 0.48, 0.20)));
    let water = materials.add(Material::water());
    let sea = meshes.add(Mesh::plane(1.0, 30));
    let mut block = |size: Vec3, at: Vec3, material| {
        commands
            .spawn((
                MeshRenderer {
                    mesh: cube,
                    material,
                },
                Collider::cuboid(Vec3::ONE),
                Transform::from_translation(at).with_scale(size),
            ))
            .id()
    };
    // The ground, with a basin to the left.
    block(
        Vec3::new(60.0, 1.0, 80.0),
        Vec3::new(30.0, -0.5, 0.0),
        grass,
    );
    block(
        Vec3::new(20.0, 1.0, 80.0),
        Vec3::new(-10.0, -4.5, 0.0),
        stone,
    );
    let wall = block(Vec3::new(3.0, 5.0, 3.0), Vec3::new(4.0, 2.5, -4.0), stone);
    let rungs: Vec<Entity> = (0..14)
        .map(|step| {
            let at = Vec3::new(8.0, 0.35 * step as f32 + 0.35, -2.42);
            block(Vec3::new(0.8, 0.06, 0.06), at, wood)
        })
        .collect();
    let back = block(Vec3::new(3.0, 5.0, 3.0), Vec3::new(8.0, 2.5, -4.0), stone);
    for rung in rungs {
        // Only what they hang on is in the way.
        commands.entity(rung).remove::<Collider>();
    }
    commands.entity(wall).insert(Climbable::default());
    commands.entity(back).insert(Climbable {
        rungs: 0.35,
        sideways: false,
    });
    commands.spawn((
        MeshRenderer {
            mesh: sea,
            material: water,
        },
        Transform::from_xyz(-10.0, -0.6, 0.0).with_scale(Vec3::new(20.0, 1.0, 80.0)),
    ));

    let states: AnimationStates = ron::from_str(STATES).expect("written above");
    let mut person = |at: Vec3, way: Vec3| {
        let mut person = commands.spawn((
            Walks(way),
            CharacterController::default(),
            Collider::capsule(0.38, 1.8),
            Swimming::default(),
            Climbing::default(),
            Transform::from_translation(at),
        ));
        let turn = Transform::default().looking_at(way + Vec3::Z * -1e-3, Vec3::Y);
        person.with_children(|person| {
            person
                .spawn((Name::new("Body"), turn))
                .with_children(|body| {
                    body.spawn((
                        Figure::default().explorer(),
                        AnimationPlayer {
                            model: "Person".into(),
                            ..Default::default()
                        },
                        states.clone(),
                        Limbs::default(),
                        Transform::from_xyz(0.0, -0.9, 0.0),
                    ));
                });
        });
        person.id()
    };
    person(Vec3::new(-3.0, 0.0, 3.0), Vec3::NEG_Z * 1.6);
    person(Vec3::new(-6.0, 0.0, 0.0), Vec3::ZERO);
    person(Vec3::new(3.8, 0.95, -1.9), Vec3::NEG_Z * 2.0);
    person(Vec3::new(8.0, 0.95, -1.9), Vec3::NEG_Z * 2.0);
    let rider = person(Vec3::new(14.0, 0.95, 8.0), Vec3::NEG_Z * 6.0);
    commands.entity(rider).insert(Rider);

    let gaits: AnimationStates = ron::from_str(GAITS).expect("written above");
    let usual = Figure::of(FigureKind::Horse);
    let player = |clip: &str| AnimationPlayer {
        model: "Horse".into(),
        clip: clip.into(),
        ..Default::default()
    };
    commands.spawn((
        Horse,
        usual,
        player(""),
        gaits,
        CharacterController::default(),
        Collider {
            offset: Vec3::Y * 0.95,
            ..Collider::capsule(0.5, 1.9)
        },
        Mount::default(),
        Transform::from_xyz(15.0, 0.05, 8.0),
    ));
    let grey = Figure {
        color: Vec3::new(0.52, 0.50, 0.48),
        hair_color: Vec3::new(0.10, 0.10, 0.11),
        vest: false,
        freckles: true,
        accent: Vec3::new(0.12, 0.11, 0.11),
        ..usual
    };
    let gold = Figure {
        color: Vec3::new(0.62, 0.36, 0.12),
        hair_color: Vec3::new(0.80, 0.70, 0.52),
        ..usual
    };
    let black = Figure {
        color: Vec3::new(0.030, 0.026, 0.028),
        vest: false,
        ..usual
    };
    for (index, (clip, look)) in [
        ("Idle", usual),
        ("Graze", grey),
        ("Walk", gold),
        ("Trot", black),
        ("Gallop", grey),
        ("Jump", usual),
    ]
    .into_iter()
    .enumerate()
    {
        let turn = Quat::from_rotation_y(-1.25);
        let at = Vec3::new(
            30.0 + (index % 3) as f32 * 3.6,
            0.0,
            (index / 3) as f32 * 3.4,
        );
        commands.spawn((
            look,
            player(clip),
            Transform::from_translation(at).with_rotation(turn),
        ));
    }
}

fn go(mut walkers: Query<(&Walks, &mut Velocity)>) {
    for (walks, mut velocity) in &mut walkers {
        velocity.linear = walks.0.with_y(velocity.linear.y);
    }
}

fn main() {
    let mut app = App::new();
    app.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    let arguments: Vec<String> = std::env::args().collect();
    let Some(folder) = arguments.get(2).filter(|_| arguments[1] == "--shot") else {
        eprintln!("usage: moves --shot <folder>");
        return;
    };
    app.insert_resource(real_audio::Audio::silent());
    app.add_plugin(real_runtime::plugin);
    app.add_systems(Stage::Startup, setup);
    app.add_systems(Stage::FixedUpdate, go);
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    app.tick(0.02);
    let find = |world: &mut World, rider: bool| {
        let mut riders = world.query_filtered::<Entity, With<Rider>>();
        let mut horses = world.query_filtered::<Entity, With<Horse>>();
        match rider {
            true => riders.single(world),
            false => horses.single(world),
        }
        .expect("both are there")
    };
    let (rider, horse) = (find(&mut app.world, true), find(&mut app.world, false));
    ride(&mut app.world, rider, horse).expect("it can be ridden");
    for (step, name) in ["first", "second", "third"].into_iter().enumerate() {
        (0..if step == 0 { 60 } else { 31 }).for_each(|_| app.tick(0.02));
        let on = app
            .world
            .get::<Transform>(horse)
            .expect("it is there")
            .translation;
        for (view, from, to) in [
            (
                "swim",
                Vec3::new(-8.0, 1.0, 3.5),
                Vec3::new(-4.0, -0.7, 0.2),
            ),
            (
                "climb",
                Vec3::new(10.6, 3.0, 2.6),
                Vec3::new(5.8, 1.9, -2.6),
            ),
            ("ride", on + Vec3::new(2.9, 2.2, -2.0), on + Vec3::Y * 1.45),
            (
                "horses",
                Vec3::new(33.5, 3.0, -7.0),
                Vec3::new(33.6, 0.9, 1.4),
            ),
        ] {
            let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
            for mut place in cameras.iter_mut(&mut app.world) {
                *place = Transform::from_translation(from).looking_at(to, Vec3::Y);
            }
            app.tick(0.0);
            let picture = renderer
                .capture(&mut app.world, 1200, 750)
                .expect("could not read the picture back");
            let path = format!("{folder}/{view}_{name}.png");
            let (width, height) = (picture.width, picture.height);
            let kind = image::ColorType::Rgba8;
            image::save_buffer(&path, &picture.rgba, width, height, kind)
                .expect("could not save the picture");
        }
    }
    println!("saved the pictures in {folder}");
}
