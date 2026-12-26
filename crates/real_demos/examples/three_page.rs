//! Takes a picture of a page written for three.js, for comparing it with what
//! three.js itself draws, see `games/tools/three_pages`:
//!
//! `cargo run -p real_demos --example three_page -- <page.js> <project folder> <picture folder> [size] [seconds] [pictures]`
//!
//! Simpler shapes for what is far away are made while pictures are drawn, a few at
//! a time. Ask for some hundred pictures to see those too.

#[cfg(target_arch = "wasm32")]
fn main() {}

#[cfg(not(target_arch = "wasm32"))]
fn main() {
    native::run();
}

#[cfg(not(target_arch = "wasm32"))]
mod native {
    use std::path::Path;

    use real_engine::prelude::*;

    const SCENE: &str = r#"(version: 1, entities: [
        (name: Some("Page"), components: {
            "Transform": (),
            "Scripts": [(file: "scripts/page.js")],
        }),
    ])"#;

    fn collect(folder: &Path, below: &str, files: &mut Vec<(String, Vec<u8>)>) {
        for entry in std::fs::read_dir(folder).expect("no such folder").flatten() {
            let name = format!("{below}{}", entry.file_name().to_string_lossy());
            match entry.path().is_dir() {
                true => collect(&entry.path(), &format!("{name}/"), files),
                false => files.push((name, std::fs::read(entry.path()).unwrap_or_default())),
            }
        }
    }

    pub fn run() {
        real_engine::show_log();
        let arguments: Vec<String> = std::env::args().skip(1).collect();
        let [page, project, pictures, rest @ ..] = &arguments[..] else {
            panic!("this needs a page, a project and a folder for the picture");
        };
        let size = rest.first().and_then(|size| size.split_once('x'));
        let size = size.and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)));
        let (width, height) = size.unwrap_or((960, 540));
        let seconds: f32 = rest.get(1).and_then(|s| s.parse().ok()).unwrap_or(1.5);

        let mut files = Vec::new();
        for kind in ["models", "images"] {
            let folder = Path::new(project).join(kind);
            if folder.is_dir() {
                collect(&folder, &format!("{kind}/"), &mut files);
            }
        }
        let text = std::fs::read(page).expect("no such page");
        files.push(("scripts/page.js".into(), text));
        files.push(("scenes/main.scene.ron".into(), SCENE.into()));
        let settings = r#"(name: "three.js page", main_scene: "scenes/main.scene.ron")"#;
        files.push(("project.ron".into(), settings.into()));

        let mut app = App::new();
        app.insert_resource(real_audio::Audio::silent());
        real_runtime::add_files(&mut app, files).expect("the files belong together");
        let mut renderer = pollster::block_on(real_engine::render::Renderer::headless(false))
            .expect("no graphics card available");
        let mut window = app.world.resource_mut::<WindowState>();
        (window.width, window.height) = (width, height);
        app.world.resource_mut::<Quality>().level = QualityLevel::High;
        let (mut slowest, start) = (0.0_f32, std::time::Instant::now());
        let steps = (seconds * 60.0) as u32;
        for step in 0..steps {
            let begin = std::time::Instant::now();
            app.tick(1.0 / 60.0);
            if step > 30 {
                slowest = slowest.max(begin.elapsed().as_secs_f32());
            }
        }
        let each = start.elapsed().as_secs_f32() / steps as f32;
        println!(
            "each step {:.2} ms, slowest {:.2} ms",
            each * 1e3,
            slowest * 1e3
        );
        // Pages can show in one picture what they drew into the one before.
        let before: u32 = rest.get(2).and_then(|n| n.parse().ok()).unwrap_or(2);
        for _ in 0..before {
            let shown = renderer.capture(&mut app.world, width, height);
            shown.expect("could not draw the page");
            app.tick(1.0 / 60.0);
        }
        let picture = renderer
            .capture(&mut app.world, width, height)
            .expect("could not read the picture back");
        std::fs::create_dir_all(pictures).expect("could not make the folder");
        let name = Path::new(page).file_stem().unwrap_or_default();
        let path = Path::new(pictures).join(format!("{}-engine.png", name.to_string_lossy()));
        let (kind, size) = (image::ColorType::Rgba8, (picture.width, picture.height));
        image::save_buffer(&path, &picture.rgba, size.0, size.1, kind)
            .expect("could not save the picture");
        println!("saved {}", path.display());
    }
}
