//! What vehicles and figures are covered with: each kind from near, from afar, in light
//! from several sides and while it moves, in both looks.
//!
//! `cargo run --example surfaces -- <folder> [name]...` saves a sheet of each, such as
//! `kart`, `ship` or `horse`.

use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_props::{Bag, Figure, FigureKind, Hair, Hat};
use real_vehicles::{Airplane, AirplaneKind, Car, CarKind, Garage, Ship, Stripes};

const TILE: [u32; 2] = [800, 600];
const COLUMNS: u32 = 3;
/// The sun from the front, from the side and from behind.
const SUNS: [Vec3; 3] = [
    Vec3::new(0.55, -0.75, 0.5),
    Vec3::new(-0.9, -0.28, 0.25),
    Vec3::new(0.25, -0.45, -0.85),
];

enum Subject {
    Car(Car),
    Airplane(Airplane),
    Ship(Ship),
    /// With the movement that shows it best.
    Figure(Box<Figure>, &'static str),
}

/// Where the camera is and what it looks at, which sun shines, and whether the
/// subject moves.
struct View {
    from: Vec3,
    to: Vec3,
    sun: usize,
    moves: bool,
}

fn view(from: [f32; 3], to: [f32; 3], sun: usize, moves: bool) -> View {
    View {
        from: from.into(),
        to: to.into(),
        sun,
        moves,
    }
}

fn views(subject: &Subject) -> Vec<View> {
    match subject {
        Subject::Car(car) => {
            let (l, h) = (car.length, car.height);
            let (front, side) = (-l * 0.5, car.width * 0.5);
            vec![
                view(
                    [-l * 0.65, h * 1.1, -l * 0.8],
                    [0.0, h * 0.42, 0.0],
                    0,
                    false,
                ),
                view([l * 0.65, h * 1.2, l * 0.8], [0.0, h * 0.42, 0.0], 2, false),
                view(
                    [-side - 1.1, h * 0.45, front * 0.9],
                    [-side, h * 0.25, front * 0.55],
                    1,
                    false,
                ),
                view(
                    [-side * 0.5, h * 0.55, front - 1.3],
                    [-side * 0.2, h * 0.38, front],
                    0,
                    false,
                ),
                view([-l * 0.9, h * 0.8, -l * 0.2], [0.0, h * 0.42, 0.0], 1, true),
                view([-l * 3.0, h * 2.2, -l * 3.0], [0.0, h * 0.4, 0.0], 0, false),
            ]
        }
        Subject::Airplane(plane) => {
            let (l, s) = (plane.length, plane.span);
            vec![
                view(
                    [-l * 0.7, l * 0.35, -l * 0.9],
                    [0.0, l * 0.12, -l * 0.02],
                    0,
                    false,
                ),
                view(
                    [l * 0.6, l * 0.4, l * 0.95],
                    [0.0, l * 0.12, l * 0.1],
                    2,
                    false,
                ),
                view(
                    [-l * 0.28, l * 0.28, -l * 0.5],
                    [0.0, l * 0.15, -l * 0.15],
                    1,
                    false,
                ),
                view(
                    [-s * 0.35, l * 0.42, l * 0.18],
                    [-s * 0.22, l * 0.14, -l * 0.08],
                    0,
                    false,
                ),
                view(
                    [-l * 0.25, l * 0.10, -l * 0.55],
                    [-l * 0.1, l * 0.05, -l * 0.1],
                    1,
                    true,
                ),
                view([-l * 3.0, l * 1.2, -l * 3.0], [0.0, l * 0.1, 0.0], 0, false),
            ]
        }
        Subject::Ship(ship) => {
            let l = ship.length;
            vec![
                view(
                    [-l * 0.75, l * 0.3, -l * 0.9],
                    [0.0, l * 0.32, 0.0],
                    0,
                    false,
                ),
                view(
                    [l * 0.45, l * 0.3, l * 0.95],
                    [0.0, l * 0.2, l * 0.2],
                    2,
                    false,
                ),
                view(
                    [-l * 0.42, l * 0.15, -l * 0.1],
                    [0.0, l * 0.09, 0.02 * l],
                    1,
                    false,
                ),
                view(
                    [l * 0.05, l * 0.32, l * 0.44],
                    [-l * 0.01, l * 0.13, 0.0],
                    0,
                    false,
                ),
                view(
                    [-l * 0.1, l * 0.42, -l * 0.62],
                    [0.0, l * 0.45, 0.0],
                    1,
                    true,
                ),
                view([-l * 3.0, l * 0.9, -l * 3.0], [0.0, l * 0.3, 0.0], 0, false),
            ]
        }
        Subject::Figure(figure, _) => {
            let h = figure.height;
            let long = if figure.kind == FigureKind::Horse {
                1.25
            } else {
                1.0
            };
            // What one looks at from close by: a face, or a shell.
            let high = match figure.kind {
                FigureKind::Person => 0.72,
                FigureKind::Horse => 0.74,
                _ => 0.55,
            };
            let far = 1.25 * h * long;
            vec![
                view([-far * 0.5, h * 0.8, -far], [0.0, h * 0.5, 0.0], 0, false),
                view(
                    [far * 0.6, h * 0.85, far * 0.95],
                    [0.0, h * 0.5, 0.0],
                    2,
                    false,
                ),
                view(
                    [-0.22 * h, h * (high + 0.08), -far * 0.62],
                    [0.0, h * high, -0.1 * h],
                    1,
                    false,
                ),
                view(
                    [-0.35 * h, h * 0.45, -far * 0.5],
                    [0.0, h * 0.30, 0.0],
                    0,
                    false,
                ),
                view([-far, h * 0.6, -far * 0.35], [0.0, h * 0.5, 0.0], 1, true),
                view([-h * 5.0, h * 2.0, -h * 7.0], [0.0, h * 0.5, 0.0], 0, false),
            ]
        }
    }
}

fn subjects() -> Vec<(&'static str, Subject)> {
    let car = |kind| Subject::Car(Car::of(kind));
    let plane = |kind| Subject::Airplane(Airplane::of(kind));
    let figure = |figure, clip| Subject::Figure(Box::new(figure), clip);
    let usual = Figure::of(FigureKind::Person);
    let (dark, pale) = (Vec3::new(0.24, 0.10, 0.055), Vec3::new(0.88, 0.58, 0.44));
    let (green, plum) = (Vec3::new(0.06, 0.26, 0.07), Vec3::new(0.24, 0.05, 0.30));
    let (black, blond) = (Vec3::new(0.012, 0.009, 0.010), Vec3::new(0.72, 0.42, 0.10));
    vec![
        ("kart", car(CarKind::Kart)),
        ("small", car(CarKind::Small)),
        ("sports", car(CarKind::Sports)),
        ("off_road", car(CarKind::OffRoad)),
        ("pickup", car(CarKind::Pickup)),
        ("van", car(CarKind::Van)),
        (
            "white",
            Subject::Car(Car {
                color: Vec3::splat(0.86),
                accent: Vec3::new(0.02, 0.10, 0.40),
                stripes: Stripes::Two,
                rack: true,
                spoiler: true,
                ..Car::of(CarKind::Small)
            }),
        ),
        ("trainer", plane(AirplaneKind::Trainer)),
        ("stunt", plane(AirplaneKind::Stunt)),
        ("biplane", plane(AirplaneKind::Biplane)),
        ("jet", plane(AirplaneKind::Jet)),
        ("ship", Subject::Ship(Ship::default())),
        ("person", figure(usual, "Walk")),
        ("hero", figure(usual.explorer(), "Run")),
        (
            "straw",
            figure(
                Figure {
                    color: dark,
                    hair: Hair::Tail,
                    hair_color: black,
                    hat: Hat::Straw,
                    hat_color: Vec3::new(0.80, 0.56, 0.20),
                    shirt: Vec3::new(0.80, 0.70, 0.50),
                    sleeves: false,
                    trousers: Vec3::new(0.05, 0.09, 0.22),
                    bag: Bag::Backpack,
                    ..usual
                },
                "Wave",
            ),
        ),
        (
            "wizard",
            figure(
                Figure {
                    color: pale,
                    hair: Hair::Long,
                    hair_color: blond,
                    hat: Hat::Pointed,
                    hat_color: plum,
                    shirt: plum,
                    boots: true,
                    scarf: true,
                    ..usual
                },
                "Cheer",
            ),
        ),
        (
            "curly",
            figure(
                Figure {
                    color: dark,
                    hair: Hair::Curly,
                    hair_color: black,
                    shirt: green,
                    vest: true,
                    width: 1.3,
                    sleeves: false,
                    trousers: Vec3::new(0.30, 0.22, 0.13),
                    ..usual
                },
                "Sit",
            ),
        ),
        (
            "cap",
            figure(
                Figure {
                    hat: Hat::Cap,
                    hair: Hair::Long,
                    freckles: true,
                    ..usual
                },
                "Climb",
            ),
        ),
        (
            "arms",
            figure(
                Figure {
                    arms_only: true,
                    ..usual.explorer()
                },
                "",
            ),
        ),
        ("crab", figure(Figure::of(FigureKind::Crab), "Snap")),
        ("chaser", figure(Figure::of(FigureKind::Chaser), "")),
        ("horse", figure(Figure::of(FigureKind::Horse), "Gallop")),
        (
            "grey",
            figure(
                Figure {
                    color: Vec3::new(0.52, 0.50, 0.48),
                    hair_color: Vec3::new(0.10, 0.10, 0.11),
                    vest: false,
                    freckles: true,
                    accent: Vec3::new(0.12, 0.11, 0.11),
                    ..Figure::of(FigureKind::Horse)
                },
                "Walk",
            ),
        ),
    ]
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((Camera::perspective(), Transform::default()));
    commands.spawn((DirectionalLight::default(), Transform::default()));
    let gray = Material::lit(srgb(0.55, 0.56, 0.58)).metallic_roughness(0.0, 0.8);
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(1.0, 1)),
            material: materials.add(gray),
        },
        Transform::default().with_scale(Vec3::new(200.0, 1.0, 200.0)),
    ));
}

/// The subject as it stands or moves, in place of the one before.
fn show(app: &mut App, subject: &Subject, moves: bool) -> Entity {
    let world = &mut app.world;
    let shown = match subject {
        Subject::Car(car) => world.spawn((*car, Transform::default())).id(),
        Subject::Airplane(plane) => world.spawn((*plane, Transform::default())).id(),
        Subject::Ship(ship) => world
            .spawn((*ship, Transform::from_xyz(0.0, ship.length * 0.085, 0.0)))
            .id(),
        Subject::Figure(figure, clip) => {
            let clip = if moves { clip } else { "Idle" };
            let player = AnimationPlayer {
                model: format!("{:?}", figure.kind),
                clip: clip.to_string(),
                ..Default::default()
            };
            let mut shown = world.spawn((**figure, Transform::default()));
            if !matches!(figure.kind, FigureKind::Chaser) && !figure.arms_only {
                shown.insert(player);
            }
            shown.id()
        }
    };
    app.tick(0.0);
    while app.world.resource::<Garage>().is_cleaning() {
        app.tick(0.0);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // Vehicles come to this place around a bend, so their wheels are turned.
    for step in (0..24).rev() {
        if moves && !matches!(subject, Subject::Figure(..) | Subject::Ship(_)) {
            let away = step as f32;
            if let Some(mut place) = app.world.get_mut::<Transform>(shown) {
                place.rotation = Quat::from_rotation_y(-0.03 * away);
                place.translation = Vec3::new(-0.0015 * away * away, 0.0, 0.11 * away);
            }
        }
        app.tick(0.02);
    }
    shown
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((folder, wanted)) = arguments.split_first() else {
        eprintln!("usage: surfaces <folder> [name]...");
        return;
    };
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    let mut app = App::new();
    app.insert_resource(Environment {
        look: Look::preset(LookPreset::Natural),
        ..Default::default()
    });
    app.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    app.insert_resource(real_audio::Audio::silent());
    app.add_plugin(real_runtime::plugin);
    app.add_systems(Stage::Startup, setup);
    app.tick(0.02);
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    let [wide, high] = TILE;
    for (name, subject) in subjects() {
        if !wanted.is_empty() && !wanted.iter().any(|wanted| wanted == name) {
            continue;
        }
        let views = views(&subject);
        let rows = (views.len() as u32).div_ceil(COLUMNS);
        let mut sheets = [(); 2].map(|_| image::RgbaImage::new(wide * COLUMNS, high * rows));
        let mut shown = None;
        for (index, view) in views.iter().enumerate() {
            if shown.is_none_or(|(_, moves)| moves != view.moves) {
                if let Some((before, _)) = shown {
                    app.world.despawn(before);
                }
                shown = Some((show(&mut app, &subject, view.moves), view.moves));
            }
            let mut cameras = app
                .world
                .query_filtered::<&mut Transform, (With<Camera>, Without<DirectionalLight>)>();
            for mut place in cameras.iter_mut(&mut app.world) {
                *place = Transform::from_translation(view.from).looking_at(view.to, Vec3::Y);
            }
            let mut suns = app
                .world
                .query_filtered::<&mut Transform, With<DirectionalLight>>();
            for mut place in suns.iter_mut(&mut app.world) {
                *place = Transform::default().looking_at(SUNS[view.sun], Vec3::Y);
            }
            for (style, sheet) in [ArtStyle::Stylized, ArtStyle::LowPoly]
                .into_iter()
                .zip(&mut sheets)
            {
                *app.world.resource_mut::<ArtStyle>() = style;
                app.tick(0.0);
                let picture = renderer
                    .capture(&mut app.world, wide, high)
                    .expect("could not read the picture back");
                let picture = image::RgbaImage::from_raw(wide, high, picture.rgba)
                    .expect("as large as it was asked for");
                let index = index as u32;
                let at = [index % COLUMNS * wide, index / COLUMNS * high];
                image::imageops::replace(sheet, &picture, at[0].into(), at[1].into());
            }
        }
        if let Some((before, _)) = shown {
            app.world.despawn(before);
        }
        for (sheet, end) in sheets.into_iter().zip(["", "_low_poly"]) {
            let path = format!("{folder}/{name}{end}.png");
            sheet.save(&path).expect("could not save the picture");
            println!("saved {path}");
        }
    }
}
