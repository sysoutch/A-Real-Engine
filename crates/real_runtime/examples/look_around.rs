//! Pictures of a project from given places, without a window and without playing it for
//! long:
//!
//! `cargo run -p real_runtime --example look_around -- <project> <pictures> "<name>=x,y,z>x,y,z ..." [prefab@x,y,z,turn ...]`
//!
//! Each picture has a name, where the camera is, and what it looks at. Prefabs of the
//! project can be put into its scene for that, turned by so many degrees.
//! `<name>=own@1280x720` is what the project's own camera shows in a window of that size, and
//! `<name>=own@1280x720/pixels` the same in pixel art.

use std::collections::HashMap;
use std::path::Path;

use real_engine::prelude::*;
use real_scene::SceneEntity;

const HELP: &str =
    "look_around <project> <pictures> \"<name>=x,y,z>x,y,z ...\" [prefab@x,y,z,turn]";
/// So that what is loaded and laid on the ground is there.
const TICKS: u32 = 20;

fn numbers(text: &str) -> Vec<f32> {
    text.split(',').map(|it| it.parse().expect(HELP)).collect()
}

fn read(folder: &Path, below: &str, files: &mut HashMap<String, Vec<u8>>) {
    for entry in std::fs::read_dir(folder)
        .expect("no such project")
        .flatten()
    {
        let name = format!("{below}{}", entry.file_name().to_string_lossy());
        match entry.path().is_dir() {
            true => read(&entry.path(), &format!("{name}/"), files),
            false => {
                let bytes = std::fs::read(entry.path()).expect("cannot read a file");
                files.insert(name, bytes);
            }
        }
    }
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [project, folder, shots, prefabs @ ..] = arguments.as_slice() else {
        panic!("{HELP}");
    };
    let mut files = HashMap::new();
    read(Path::new(project), "", &mut files);
    let mut app = App::new();
    app.insert_resource(Quality {
        level: QualityLevel::High,
        auto_tune: false,
        ..Default::default()
    });
    app.insert_resource(real_audio::Audio::silent());
    real_runtime::add_files(&mut app, files.into_iter().collect()).expect("not a project");
    app.tick(0.02);
    for prefab in prefabs {
        let (name, place) = prefab.split_once('@').expect(HELP);
        let [x, y, z, turn] = numbers(place)[..] else {
            panic!("{HELP}");
        };
        let mut transform = Transform::from_xyz(x, y, z);
        transform.rotation = Quat::from_rotation_y(turn.to_radians());
        let object = SceneEntity {
            prefab: Some(name.into()),
            ..Default::default()
        };
        let object = real_scene::spawn_one(&mut app.world, &object).expect("no such prefab");
        app.world.entity_mut(object).insert(transform);
    }
    for _ in 0..TICKS {
        app.tick(1.0 / 60.0);
    }
    let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
        .expect("no graphics card available");
    std::fs::create_dir_all(folder).expect("could not make the folder for the pictures");
    for shot in shots.split_whitespace() {
        let (name, places) = shot.split_once('=').expect(HELP);
        app.tick(0.0);
        let size = match places.strip_prefix("own@") {
            Some(size) => {
                let (size, pixels) = match size.strip_suffix("/pixels") {
                    Some(size) => (size, true),
                    None => (size, false),
                };
                app.insert_resource(match pixels {
                    true => ArtStyle::PixelArt,
                    false => ArtStyle::Stylized,
                });
                let (width, height) = size.split_once('x').expect(HELP);
                [width, height].map(|it| it.parse().expect(HELP))
            }
            None => {
                look(&mut app, places);
                [960, 600]
            }
        };
        let picture = renderer
            .capture(&mut app.world, size[0], size[1])
            .expect("could not read the picture back");
        image::save_buffer(
            format!("{folder}/{name}.png"),
            &picture.rgba,
            picture.width,
            picture.height,
            image::ColorType::Rgba8,
        )
        .expect("could not save the picture");
    }
}

fn look(app: &mut App, places: &str) {
    let (from, to) = places.split_once('>').expect(HELP);
    let [from, to] = [from, to].map(|it| Vec3::from_slice(&numbers(it)));
    // The scripts of the camera moved it, so it is put there after them.
    let mut cameras = app.world.query_filtered::<&mut Transform, With<Camera>>();
    for mut place in cameras.iter_mut(&mut app.world) {
        *place = Transform::from_translation(from).looking_at(to, Vec3::Y);
    }
    app.update_transforms();
}
