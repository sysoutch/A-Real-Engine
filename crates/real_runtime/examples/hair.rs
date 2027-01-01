//! Every style of hair and every beard in the four looks, from the front and from behind, and below hats.
//!
//! `cargo run --example hair -- <folder> [style]...` saves a sheet of each style, such as `quiff`,
//! or of all.

use real_engine::prelude::*;
use real_props::{Beard, Figure, FigureKind, Hair, HairLook, Hat};

const TILE: [u32; 2] = [560, 620];
const LOOKS: [HairLook; 4] = [
    HairLook::Cartoon,
    HairLook::Stylized,
    HairLook::Realistic,
    HairLook::LowPoly,
];
/// Where the camera is around the head, in turns.
const TURNS: [f32; 4] = [0.07, -0.16, 0.34, 0.5];

fn styles() -> Vec<(&'static str, Figure)> {
    let usual = Figure::of(FigureKind::Person);
    let (pale, dark) = (Vec3::new(0.88, 0.58, 0.44), Vec3::new(0.24, 0.10, 0.055));
    let (red, blond) = (Vec3::new(0.62, 0.030, 0.022), Vec3::new(0.72, 0.42, 0.10));
    let (black, brown) = (
        Vec3::new(0.022, 0.016, 0.018),
        Vec3::new(0.16, 0.060, 0.022),
    );
    let of = |hair, hair_color, color| Figure {
        hair,
        hair_color,
        color,
        ..usual
    };
    let bearded = |beard, hair, hair_color| Figure {
        beard,
        ..of(hair, hair_color, pale)
    };
    vec![
        ("short", of(Hair::Short, brown, pale)),
        ("long", of(Hair::Long, blond, pale)),
        ("tail", of(Hair::Tail, black, dark)),
        ("curly", of(Hair::Curly, black, dark)),
        ("bob", of(Hair::Bob, brown, pale)),
        ("bun", of(Hair::Bun, blond, pale)),
        ("quiff", of(Hair::Quiff, red, pale)),
        ("stubble", bearded(Beard::Stubble, Hair::Short, brown)),
        ("mustache", bearded(Beard::Mustache, Hair::Quiff, black)),
        ("goatee", bearded(Beard::Goatee, Hair::None, brown)),
        ("sideburns", bearded(Beard::Sideburns, Hair::Curly, red)),
        ("full", bearded(Beard::Full, Hair::Short, brown)),
        ("beard", bearded(Beard::Long, Hair::Long, blond)),
        ("braided", bearded(Beard::Braided, Hair::None, red)),
        ("hero", usual.explorer()),
        (
            "cap",
            Figure {
                hat: Hat::Cap,
                ..of(Hair::Long, red, pale)
            },
        ),
        (
            "straw",
            Figure {
                hat: Hat::Straw,
                ..of(Hair::Tail, brown, pale)
            },
        ),
    ]
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<Material>>,
) {
    commands.spawn((Camera::perspective(), Transform::default()));
    let sun = Transform::from_xyz(-2.0, 3.6, -3.2).looking_at(Vec3::ZERO, Vec3::Y);
    commands.spawn((DirectionalLight::default(), sun));
    let gray = Material::lit(srgb(0.50, 0.46, 0.44)).metallic_roughness(0.0, 0.9);
    commands.spawn((
        MeshRenderer {
            mesh: meshes.add(Mesh::plane(1.0, 1)),
            material: materials.add(gray),
        },
        Transform::default().with_scale(Vec3::new(200.0, 1.0, 200.0)),
    ));
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let Some((folder, wanted)) = arguments.split_first() else {
        eprintln!("usage: hair <folder> [style]...");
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
    for (name, figure) in styles() {
        if !wanted.is_empty() && !wanted.iter().any(|wanted| wanted == name) {
            continue;
        }
        let (columns, rows) = (TURNS.len() as u32, LOOKS.len() as u32);
        let mut sheet = image::RgbaImage::new(wide * columns, high * rows);
        for (row, hair_look) in LOOKS.into_iter().enumerate() {
            let figure = Figure {
                hair_look,
                ..figure
            };
            let shown = app.world.spawn((figure, Transform::default())).id();
            app.tick(0.02);
            for (column, turn) in TURNS.into_iter().enumerate() {
                let turn = turn * std::f32::consts::TAU;
                let aim = Vec3::new(0.0, figure.height * 0.765, 0.02);
                let from = aim + Vec3::new(-turn.sin() * 1.28, 0.16, -turn.cos() * 1.28);
                let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
                for mut place in cameras.iter_mut(&mut app.world) {
                    *place = Transform::from_translation(from).looking_at(aim, Vec3::Y);
                }
                app.tick(0.0);
                let picture = renderer
                    .capture(&mut app.world, wide, high)
                    .expect("no picture");
                let tile = image::RgbaImage::from_raw(wide, high, picture.rgba).expect("a picture");
                let at = (column as u32 * wide, row as u32 * high);
                image::imageops::replace(&mut sheet, &tile, at.0 as i64, at.1 as i64);
            }
            app.world.despawn(shown);
        }
        let file = std::path::Path::new(folder).join(format!("{name}.png"));
        sheet.save(file).expect("could not save the picture");
    }
}
