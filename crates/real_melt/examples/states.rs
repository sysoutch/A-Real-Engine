//! Pictures of a rock while a weapon melts it: cold, glowing, dripping, with a
//! crater and a hole, and cold again.
//!
//! `cargo run -p real_melt --example states -- <folder> [high|medium|low|lowest] [width]x[height] [low-poly]`

use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_melt::{Heat, Meltable};

const STEP: f32 = 1.0 / 60.0;

fn game(quality: QualityLevel, low_poly: bool) -> App {
    let mut app = App::new();
    app.add_plugin(real_melt::plugin);
    app.world.resource_mut::<Quality>().level = quality;
    app.world.resource_mut::<Quality>().auto_tune = false;
    if low_poly {
        *app.world.resource_mut::<ArtStyle>() = ArtStyle::LowPoly;
    }
    let mut meshes = app.world.resource_mut::<Assets<Mesh>>();
    let shapes = [
        meshes.add(Mesh::rock(Vec3::new(2.4, 3.2, 2.0), 3, 5)),
        meshes.add(Mesh::rock(Vec3::new(2.8, 2.0, 2.4), 8, 5)),
        meshes.add(Mesh::cuboid(Vec3::new(1.4, 1.4, 1.4))),
        meshes.add(Mesh::plane(60.0, 1)),
    ];
    let mut materials = app.world.resource_mut::<Assets<Material>>();
    let rock = materials.add(Material::rock());
    let block = materials.add(Material::lit(srgb(0.55, 0.42, 0.32)));
    let floor = materials.add(Material::lit(srgb(0.24, 0.24, 0.25)));
    for (mesh, material, x, y, z) in [
        (shapes[0], rock, -1.5, 0.0, 0.0),
        (shapes[1], rock, 1.5, 0.0, 0.0),
        (shapes[2], block, 3.6, 0.7, 0.4),
    ] {
        let place = Transform::from_xyz(x, y, z).with_rotation(Quat::from_rotation_y(x));
        let shown = MeshRenderer { mesh, material };
        app.world.spawn((Meltable::default(), shown, place));
    }
    let (mesh, material) = (shapes[3], floor);
    app.world.spawn(MeshRenderer { mesh, material });
    app.world.spawn((
        DirectionalLight::default(),
        Transform::default().looking_at(Vec3::new(0.55, -0.75, -0.6), Vec3::Y),
    ));
    app.world.spawn((
        Camera::default(),
        Transform::from_xyz(0.9, 2.1, 5.6).looking_at(Vec3::new(0.9, 1.3, 0.0), Vec3::Y),
    ));
    app
}

/// Holds a beam onto three places for a while.
fn burn(app: &mut App, seconds: f32) {
    let from = Vec3::new(0.9, 2.1, 5.6);
    for _ in 0..(seconds / STEP) as u32 {
        for to in [
            Vec3::new(-1.45, 1.7, 0.0),
            Vec3::new(1.5, 1.0, 0.0),
            Vec3::new(3.5, 0.9, 0.5),
        ] {
            let way = (to - from).normalize();
            if let Some(hit) = real_melt::ray(&mut app.world, from, way, 50.0) {
                let beam = Heat {
                    from: hit.at - way * 0.1,
                    to: hit.at + way * 0.45,
                    radius: 0.35,
                    heat: 5.0 * STEP,
                    end: 0.4,
                    melt: 0.0,
                };
                real_melt::heat(&mut app.world, &beam);
            }
        }
        app.tick(STEP);
    }
}

fn main() {
    real_engine::show_log();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let folder = arguments.first().map_or("target/melt", String::as_str);
    let quality = match arguments.get(1).map(String::as_str) {
        Some("medium") => QualityLevel::Medium,
        Some("low") => QualityLevel::Low,
        Some("lowest") => QualityLevel::Lowest,
        _ => QualityLevel::High,
    };
    let size = arguments.get(2).and_then(|size| size.split_once('x'));
    let size = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
    let (width, height) = size.unwrap_or((1280, 720));
    std::fs::create_dir_all(folder).expect("could not make the folder");
    let mut renderer = pollster::block_on(Renderer::headless(false)).expect("no graphics card");
    let mut app = game(quality, arguments.iter().any(|a| a == "low-poly"));
    if let Ok(name) = std::env::var("LOWER") {
        let part = QualityPart::from_name(&name).unwrap();
        app.world
            .resource_mut::<Quality>()
            .set_part(part, Some(Detail::Off));
    }
    for _ in 0..30 {
        app.tick(STEP);
    }
    let mut save = |app: &mut App, name: &str| {
        let picture = renderer.capture(&mut app.world, width, height);
        let picture = picture.expect("could not read the picture back");
        let path = format!("{folder}/{name}.png");
        image::save_buffer(&path, &picture.rgba, width, height, image::ColorType::Rgba8)
            .expect("could not save the picture");
        println!("saved {path}");
    };
    save(&mut app, "1_cold");
    for (name, seconds) in [
        ("2_glowing", 0.4),
        ("3_dripping", 1.0),
        ("4_crater", 2.0),
        ("5_hole", 5.0),
    ] {
        burn(&mut app, seconds);
        save(&mut app, name);
    }
    for (name, seconds) in [("6_cooling", 2.0), ("7_cooled", 30.0)] {
        for _ in 0..(seconds / STEP) as u32 {
            app.tick(STEP);
        }
        save(&mut app, name);
    }
    println!("still hot: {}", real_melt::is_hot(&mut app.world, None));
}
