//! Fur in all its kinds: short, long, in tufts, curly, and on a horse that gallops.
//!
//! `cargo run --example fur` shows it in a window. `-- --shot <folder>` saves pictures from near
//! and far and in every quality, and `-- --time` says how long they take.

use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_props::{Figure, FigureKind};

const SIZE: (u32, u32) = (1600, 900);
/// Pictures whose time is measured.
const FRAMES: u32 = 60;

/// From where pictures are taken: a name, the place of the camera and what it looks at.
const VIEWS: [(&str, Vec3, Vec3); 5] = [
    ("all", Vec3::new(0.0, 1.5, 4.6), Vec3::new(0.0, 0.45, 0.0)),
    (
        "near",
        Vec3::new(-1.1, 0.7, 1.35),
        Vec3::new(-1.25, 0.45, 0.0),
    ),
    (
        "curly",
        Vec3::new(1.0, 0.75, 1.3),
        Vec3::new(1.25, 0.4, 0.0),
    ),
    ("rug", Vec3::new(0.3, 0.55, 2.3), Vec3::new(0.0, 0.0, 1.35)),
    ("far", Vec3::new(0.0, 4.0, 16.0), Vec3::new(0.0, 0.5, 0.0)),
];

/// Kinds of fur with their colors.
fn kinds() -> [(Vec4, Fur); 5] {
    let tips = |color: Vec3| color.extend(1.0);
    [
        (
            srgb(0.80, 0.42, 0.14),
            Fur {
                lay: Vec3::new(0.0, -0.45, 0.0),
                ..Fur::new(0.07)
            },
        ),
        (
            srgb(0.62, 0.62, 0.64),
            Fur {
                tufts: 0.9,
                lay: Vec3::new(0.0, -0.75, 0.2),
                tips: tips(Vec3::splat(1.7)),
                ..Fur::new(0.12)
            },
        ),
        (
            srgb(0.45, 0.27, 0.15),
            Fur {
                lay: Vec3::new(0.0, -0.9, 0.0),
                density: 14.0,
                shine: 0.7,
                ..Fur::new(0.018)
            },
        ),
        (
            srgb(0.93, 0.90, 0.83),
            Fur {
                curl: 1.0,
                density: 5.0,
                thickness: 0.9,
                lay: Vec3::ZERO,
                shine: 0.05,
                tufts: 0.7,
                ..Fur::new(0.07)
            },
        ),
        (
            srgb(0.86, 0.35, 0.55),
            Fur {
                lay: Vec3::ZERO,
                density: 6.0,
                wind: 0.4,
                ..Fur::new(0.05)
            },
        ),
    ]
}

/// Stripes, and a round place without hairs in the middle.
fn rug() -> [Image; 2] {
    const SIDE: u32 = 256;
    let image = |color: &dyn Fn(f32, f32) -> [u8; 3]| {
        let mut rgba = Vec::new();
        for at in 0..SIDE * SIDE {
            let [x, y] = [at % SIDE, at / SIDE].map(|at| (at as f32 + 0.5) / SIDE as f32 - 0.5);
            rgba.extend(color(x, y));
            rgba.push(255);
        }
        Image {
            width: SIDE,
            height: SIDE,
            rgba,
            nearest: false,
        }
    };
    [
        image(&|x, _| match (x * 10.0).floor() as i32 % 2 == 0 {
            true => [232, 220, 196],
            false => [60, 92, 124],
        }),
        image(&|x, y| [((x * x + y * y).sqrt() * 2500.0 - 250.0).clamp(0.0, 255.0) as u8; 3]),
    ]
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
    mut images: ResMut<Assets<Image>>,
) {
    let (_, eye, aim) = VIEWS[0];
    commands.spawn((
        Camera::perspective(),
        Transform::from_translation(eye).looking_at(aim, Vec3::Y),
    ));
    let sun = Transform::from_xyz(3.0, 5.0, 4.0).looking_at(Vec3::ZERO, Vec3::Y);
    commands.spawn((DirectionalLight::default(), sun));
    let floor = materials.add(Material::lit(srgb(0.55, 0.50, 0.44)).metallic_roughness(0.0, 0.9));
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(60.0, 8)),
            material: floor,
        },
        Transform::default(),
    ));
    let ball = meshes.add(Mesh::sphere(0.45));
    for (at, (color, fur)) in kinds().into_iter().enumerate() {
        let material = materials.add(Material::lit(color).with_fur(fur));
        commands.spawn((
            MeshRenderer {
                mesh: ball,
                material,
            },
            Transform::from_xyz((at as f32 - 2.0) * 1.25, 0.5, 0.0),
        ));
    }
    let [stripes, long] = rug().map(|image| images.add(image));
    let mut carpet = Material::lit(Vec4::ONE).with_fur(Fur {
        lay: Vec3::ZERO,
        ..Fur::new(0.05)
    });
    carpet.texture = Some(stripes);
    carpet.fur_texture = Some(long);
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::cuboid(Vec3::new(1.8, 0.03, 0.9))),
            material: materials.add(carpet),
        },
        Transform::from_xyz(0.0, 0.03, 1.45),
    ));
    commands.spawn((
        Figure::of(FigureKind::Horse),
        AnimationPlayer {
            model: "Horse".into(),
            clip: "Gallop".into(),
            ..Default::default()
        },
        Transform::from_xyz(-0.6, 0.0, -3.2).with_rotation(Quat::from_rotation_y(1.2)),
    ));
}

fn look(app: &mut App, (_, eye, aim): (&str, Vec3, Vec3)) {
    let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
    for mut place in cameras.iter_mut(&mut app.world) {
        *place = Transform::from_translation(eye).looking_at(aim, Vec3::Y);
    }
    app.tick(1.0 / 60.0);
}

fn main() {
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
    real_animation::plugin(&mut app);
    app.add_plugin(real_props::plugin);
    app.add_systems(Stage::Startup, setup);
    app.tick(0.0);
    let arguments: Vec<String> = std::env::args().collect();
    let Some(wanted) = arguments.get(1) else {
        app.run().expect("the window closed with an error");
        return;
    };
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    if wanted == "--time" {
        for view in VIEWS {
            look(&mut app, view);
            renderer.time_frames(&mut app.world, SIZE, 10);
            let hairy = renderer.time_frames(&mut app.world, SIZE, FRAMES);
            app.world.insert_resource(ArtStyle::LowPoly);
            renderer.time_frames(&mut app.world, SIZE, 10);
            let bare = renderer.time_frames(&mut app.world, SIZE, FRAMES);
            app.world.insert_resource(ArtStyle::Stylized);
            println!(
                "{:>8} {hairy:.2} ms, {bare:.2} ms in low poly without it",
                view.0
            );
        }
        return;
    }
    let folder = std::path::PathBuf::from(arguments.get(2).expect("--shot needs a folder"));
    std::fs::create_dir_all(&folder).expect("could not make the folder");
    let mut save = |app: &mut App, name: &str| {
        let picture = renderer
            .capture(&mut app.world, SIZE.0, SIZE.1)
            .expect("no picture");
        let kind = image::ColorType::Rgba8;
        let file = folder.join(format!("{name}.png"));
        image::save_buffer(file, &picture.rgba, picture.width, picture.height, kind)
            .expect("could not save the picture");
    };
    for view in VIEWS {
        look(&mut app, view);
        save(&mut app, view.0);
    }
    look(&mut app, VIEWS[0]);
    for level in [
        QualityLevel::Lowest,
        QualityLevel::Low,
        QualityLevel::Medium,
        QualityLevel::Ultra,
    ] {
        app.world.resource_mut::<Quality>().level = level;
        save(&mut app, &format!("quality_{level:?}").to_lowercase());
    }
}
