//! Turns the animations of a 3D model into pictures for a 2D game, side by side
//! in one image:
//!
//! `cargo run -p real_demos --example sprite_sheet -- hero.glb hero.png 256 90 Idle:4 Run:8 Jump:1@0.4`
//!
//! After the two files come the size of one picture in pixels and how far the
//! model is turned, in degrees: 90 looks to the right. Then the animations with
//! the number of pictures of each, spread over its length. `@0.4` takes a single
//! picture at that part of the animation instead. `turn:8` turns the model
//! around once in eight pictures, `still` takes one as it stands.
//!
//! `hero_normal.png` next to it says where everything faces, for 2D lights.

use std::path::PathBuf;

use real_animation::AnimationPlayer;
use real_engine::prelude::*;
use real_engine::render::Renderer;
use real_runtime::pack_file;
use real_scene::{spawn_one, SceneEntity};
use real_sprites::cutout::{cut_out, normals};

const HELP: &str = "sprite_sheet <model> <picture> <pixels> <degrees> <animation:count>...";

fn main() {
    real_engine::show_log();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [model, picture, size, turn, clips @ ..] = arguments.as_slice() else {
        panic!("{HELP}");
    };
    let size: u32 = size.parse().expect(HELP);
    let turn: f32 = turn.parse().expect(HELP);

    let mut app = App::new();
    app.add_plugin(real_runtime::plugin);
    let path = PathBuf::from(model);
    let bytes = std::fs::read(&path).expect("cannot read the model");
    let bytes = pack_file(&path, &bytes).expect("the model cannot be used");
    let world = &mut app.world;
    real_runtime::add_model(world, "model", &bytes).expect("the model cannot be used");
    let description = SceneEntity {
        prefab: Some("model".into()),
        ..Default::default()
    };
    let root = spawn_one(world, &description).expect("the model cannot be used");
    let mut place = world.get_mut::<Transform>(root).unwrap();
    place.rotation = Quat::from_rotation_y(turn.to_radians()) * place.rotation;
    let standing = place.rotation;

    // Light from the upper left, and enough from everywhere for a picture that
    // stands in front of a bright background.
    world.spawn((
        DirectionalLight {
            shadows: false,
            ..Default::default()
        },
        Transform::from_xyz(-1.2, 1.8, 2.2).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    let mut environment = world.resource_mut::<Environment>();
    environment.fog_density = 0.0;
    world.resource_mut::<Quality>().level = QualityLevel::Ultra;
    app.update_transforms();

    let world = &mut app.world;
    let mut parts = world.query::<(&GlobalTransform, &MeshRenderer)>();
    let meshes = world.resource::<Assets<Mesh>>();
    let points = parts.iter(world).flat_map(|(place, part)| {
        let vertices = meshes
            .get(part.mesh)
            .into_iter()
            .flat_map(|mesh| &mesh.vertices);
        vertices.map(|vertex| place.0.transform_point3(vertex.position.into()))
    });
    let (low, high) = points.fold(
        (Vec3::INFINITY, Vec3::NEG_INFINITY),
        |(low, high), point| (low.min(point), high.max(point)),
    );
    // Room for arms and legs that reach out, with the feet close to the edge.
    let wide = low.x.abs().max(high.x.abs()) * 2.0;
    let height = ((high.y - low.y) * 1.2).max(wide * 1.04);
    let center = Vec3::new(0.0, low.y + height * 0.46, 20.0);
    let camera = world
        .spawn((
            Camera::orthographic(height),
            Transform::from_translation(center),
        ))
        .id();
    println!(
        "one picture is {height:.2} meters high, the feet are at {:.3} of it",
        0.5 + 0.46
    );

    let mut frames = Vec::new();
    for clip in clips {
        let (name, count) = clip.split_once(':').unwrap_or((clip, "1"));
        match count.split_once('@') {
            Some((_, at)) => frames.push((name, at.parse::<f32>().expect(HELP))),
            None => {
                let count: u32 = count.parse().expect(HELP);
                frames.extend((0..count).map(|index| (name, index as f32 / count as f32)));
            }
        }
    }

    let mut renderer =
        pollster::block_on(Renderer::headless(false)).expect("no graphics card available");
    let wide = size * frames.len() as u32;
    let mut sheet = image::RgbaImage::new(wide, size);
    let mut bumps = image::RgbaImage::new(wide / 2, size / 2);
    for (index, (name, at)) in frames.iter().enumerate() {
        if matches!(*name, "turn" | "still") {
            let mut place = app.world.get_mut::<Transform>(root).unwrap();
            place.rotation = Quat::from_rotation_y(at * std::f32::consts::TAU) * standing;
            app.tick(0.0);
        }
        let clips = app.world.resource::<Assets<AnimationClip>>();
        let clip = real_animation::find_clip(clips, "model", name);
        let length = match clip {
            Some(clip) => clips.get(clip).unwrap().duration,
            None if matches!(*name, "turn" | "still") => 0.0,
            None => panic!("there is no animation named {name}"),
        };
        let mut players = app.world.query::<&mut AnimationPlayer>();
        for mut player in players.iter_mut(&mut app.world) {
            *player = AnimationPlayer {
                clip: name.to_string(),
                model: "model".into(),
                ..Default::default()
            };
        }
        let steps = 40;
        app.tick(0.0);
        for _ in 0..steps {
            app.tick(length * at / steps as f32);
        }
        let shot = cut_out(&mut renderer, &mut app.world, camera, (size, size));
        image::imageops::replace(&mut sheet, &shot, index as i64 * size as i64, 0);
        let shot = normals(&mut renderer, &mut app.world, camera, (size, size));
        image::imageops::replace(&mut bumps, &shot, index as i64 * size as i64 / 2, 0);
    }
    sheet.save(picture).expect("could not save the picture");
    let (stem, ending) = picture.rsplit_once('.').expect(HELP);
    let normals = format!("{stem}_normal.{ending}");
    bumps.save(normals).expect("could not save the picture");
    println!(
        "saved {picture}: {} pictures of {size} pixels",
        frames.len()
    );
}
