//! Pictures of many 3D models in one image, to compare them:
//!
//! `cargo run -p real_demos --example model_sheet -- sheet.png 40 a.glb b.glb`
//!
//! The number is how far they are turned, in degrees. Each model fills its
//! picture. With `--low` before the files, they are shown in the low-poly look.
//! `Run@0.4` before a file shows that part of its animation.

use std::path::PathBuf;

use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_runtime::pack_file;
use real_scene::{spawn_one, SceneEntity};

const HELP: &str = "model_sheet <picture> <degrees> [--low] [clip@part] <model>...";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [picture, turn, rest @ ..] = arguments.as_slice() else {
        panic!("{HELP}");
    };
    let turn: f32 = turn.parse().expect(HELP);
    let mut renderer = pollster::block_on(Renderer::headless(false)).expect("no graphics card");
    let (mut low, mut moment) = (false, None);
    let files = rest
        .iter()
        .filter(|word| !word.contains('@') && *word != "--low");
    // A few models get large pictures.
    let side = if files.count() < 5 { 900 } else { 480 };
    let mut shown = Vec::new();
    for word in rest {
        if word == "--low" {
            low = true;
        } else if let Some((clip, part)) = word.split_once('@') {
            moment = Some((clip, part.parse::<f32>().expect(HELP)));
        } else {
            shown.push(show(
                &mut renderer,
                &PathBuf::from(word),
                side,
                turn,
                low,
                moment,
            ));
        }
    }
    let columns = (shown.len() as f32).sqrt().ceil().max(1.0) as u32;
    let columns = columns.max((shown.len() as u32).min(4));
    let rows = (shown.len() as u32).div_ceil(columns);
    let mut sheet = image::RgbaImage::new(columns * side, rows * side);
    for (index, one) in shown.iter().enumerate() {
        let (x, y) = (index as u32 % columns, index as u32 / columns);
        image::imageops::replace(&mut sheet, one, (x * side) as i64, (y * side) as i64);
    }
    sheet.save(picture).expect("could not save the picture");
}

fn show(
    renderer: &mut Renderer,
    path: &std::path::Path,
    side: u32,
    turn: f32,
    low: bool,
    moment: Option<(&str, f32)>,
) -> image::RgbaImage {
    let mut app = App::new();
    app.add_plugin(real_runtime::plugin);
    let world = &mut app.world;
    // The lighter version belongs to it, if there is one.
    let lighter = path.with_file_name(format!(
        "{}_low.glb",
        path.file_stem().unwrap_or_default().to_string_lossy()
    ));
    for (name, path) in [("model.glb", path), ("model_low.glb", &lighter)] {
        let Ok(bytes) = std::fs::read(path) else {
            assert!(name != "model.glb", "cannot read {}", path.display());
            continue;
        };
        let bytes = pack_file(path, &bytes).expect("the model cannot be used");
        real_runtime::add_model(world, name, &bytes).expect("the model cannot be used");
    }
    let description = SceneEntity {
        prefab: Some("model.glb".into()),
        ..Default::default()
    };
    let root = spawn_one(world, &description).expect("the model cannot be used");
    app.update_transforms();
    let world = &mut app.world;
    let mut parts = world.query::<(&GlobalTransform, &MeshRenderer)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let points = parts.iter(world).flat_map(|(place, part)| {
        let vertices = meshes.get(part.mesh).into_iter();
        let vertices = vertices.flat_map(|mesh| &mesh.vertices);
        vertices.map(|vertex| place.0.transform_point3(vertex.position.into()))
    });
    let (low_end, high_end) = points.fold(
        (Vec3::INFINITY, Vec3::NEG_INFINITY),
        |(low, high), point| (low.min(point), high.max(point)),
    );
    let size = (high_end - low_end).length().max(1e-3);
    let middle = (low_end + high_end) * 0.5;
    *world.resource_mut::<ArtStyle>() = match low {
        true => ArtStyle::LowPoly,
        false => ArtStyle::Stylized,
    };
    let mut environment = world.resource_mut::<Environment>();
    environment.fog_density = 0.0;
    environment.shadow_distance = size * 3.0;
    let gray = Material::lit(srgb(0.50, 0.52, 0.55)).metallic_roughness(0.0, 0.9);
    let material = world.resource_mut::<Assets<Material>>().add(gray);
    let mesh = world
        .resource_mut::<Assets<Mesh>>()
        .add(Mesh::plane(1.0, 1));
    world.spawn((
        MeshRenderer { mesh, material },
        Transform::from_translation(middle.with_y(low_end.y)).with_scale(Vec3::splat(size * 30.0)),
    ));
    let way = Quat::from_rotation_y(turn.to_radians()) * Quat::from_rotation_x(-0.32) * Vec3::NEG_Z;
    // Models look to negative Z, so that is where the camera is.
    let eye = middle + Vec3::new(way.x, -way.y * -1.0, way.z) * size * 1.45;
    let eye = eye.with_y(middle.y + size * 0.48);
    world.spawn((
        Camera {
            projection: Projection::Perspective {
                fov_y: 0.62,
                near: size * 0.01,
                far: size * 60.0,
            },
            ..Camera::perspective()
        },
        Transform::from_translation(eye).looking_at(middle, Vec3::Y),
    ));
    world.spawn((
        DirectionalLight::default(),
        Transform::from_xyz(-1.0, 1.7, -1.3).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let _ = root;
    if let Some((clip, _)) = moment {
        let mut players = world.query::<&mut AnimationPlayer>();
        for mut player in players.iter_mut(world) {
            player.clip = clip.into();
            player.fade = 0.0;
        }
    }
    app.tick(0.001);
    if let Some((_, part)) = moment {
        app.tick(part);
    }
    for _ in 0..3 {
        app.tick(0.0);
    }
    let picture = renderer
        .capture(&mut app.world, side, side)
        .expect("could not read the picture back");
    image::RgbaImage::from_raw(picture.width, picture.height, picture.rgba).expect("its size")
}
